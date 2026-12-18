#pragma once
inline FHeroDriverPose EuroDriverRig(bool Mc)
{
    return Mc?FHeroDriverPose{{23.,-37.,74.},{-37.,-37.,102.},{-14.,-37.,59.},18.5}:
              FHeroDriverPose{{27.,-37.,79.},{-34.,-37.,108.},{-10.,-37.,64.},19.0};
}
inline bool EuroRoadView(bool Mc,bool Passenger,FVector& Eye,FVector& Target)
{
    const auto R=EuroDriverRig(Mc);
    Eye=R.Helmet+FVector(5.2,Passenger?74.:0.,.36);
    Target={320.,Passenger?27.:Eye.Y,Mc?63.:70.};
    return true;
}
#include "RoadDb11Waterfall.h"
#include "RoadMc20InstrumentBrow.h"

namespace EuroRoad
{
    inline bool McLcdQaLegacy()
    {
        static const bool Restore=FParse::Param(FCommandLine::Get(),TEXT("SimAppSolRoadR6"));
        return Restore;
    }
    inline FVector Gauge(bool Mc)
    {
        return Mc?(McLcdQaLegacy()?FVector(45.,-37.,81.):FVector(43.,-36.65,78.45)):FVector(49.,-37.,88.);
    }
    inline void RoundedPanel(FMesh& M,FVector C,double D,double W,double H,double Lean,FColor Edge,FColor Fill)
    {
        const auto At=[&](double A,double T,double Depth){return C+FVector(Depth+Lean*T*FMesh::Round(FMath::Sin(A),.31),
            W*T*FMesh::Round(FMath::Cos(A),.32),H*T*FMesh::Round(FMath::Sin(A),.33));};
        // perimeter facing the cabin, not a solid slab
        M.Patch(4,44,[&](int J,int K){
            return At(-2.*PI*K/44.,1.-.035*J, D*(1.-J/3.));
        },Edge,true);
        M.Patch(4,44,[&](int J,int K){
            return At(-2.*PI*K/44.,.895*(1.-J/3.),.09);
        },Fill,true);
    }
    inline void Chair(FMesh& M,bool Mc,double Y0)
    {
        const FColor Stitch=Mc?Blue:Lime;
        const double Seat=Mc?35.:40.;
        const double Back=Mc?95.:99.;
        HeroRoad::Cushion(M,Y0,-19.,Seat,21.5,29.,!Mc);
        const auto BackAt=[&](double T,double A){
            const double Spread=13.5+9.7*Bell((T-.48)/.34)-5.68*Ease((T-.77)/.23);
            const double Side=FMesh::Round(FMath::Cos(A),.60), Depth=FMesh::Round(FMath::Sin(A),.72);
            return FVector(-36.-(Mc?24.:26.)*T+(4.4+3.5*Bell((T-.45)/.32)*Sq(Side))*Depth+
                4.4*Sq(Side),Y0+Side*Spread,FMath::Lerp(Seat-2.,Back,T));
        };
        if(Mc)
        {
            constexpr double Below=.685, Above=.808, HalfAngle=1.045;
            for(FSpan S0:{FSpan{0.,Below},FSpan{Above,1.}})
                M.Skin(18,34,[&](int J,double A){return BackAt(FMath::Lerp(S0.Low,S0.High,J/17.),A);},Hide,false);
            for(double Centre:{0.,UE_DOUBLE_PI})
            {
                // These are the two surviving seat shells; no patch is
                // produced between them in the harness-hole interval.
                M.Patch(11,20,[&](int J,int K) {
                    return BackAt(FMath::Lerp(Below,Above,J/10.),Centre+HalfAngle*(1.-2.*K/19.));
                },Hide);
                const double Orientation=Centre==0.?1.:-1.;
                M.Patch(11,9,[&](int J,int K){
                    const double T=FMath::Lerp(Below,Above,J/10.);
                    const double V=(Orientation>0.?K:8-K)/8.;
                    return FMath::Lerp(BackAt(T,Centre-HalfAngle),BackAt(T,Centre+HalfAngle),V);
                },Carbon);
            }
            for(double T:{Below,Above})
                M.Patch(11,9,[&](int J,int K){
                    const double B=T==Below?K/8.:(8-K)/8.;
                    const double A=FMath::Lerp(HalfAngle,PI-HalfAngle,J/10.);
                    return FMath::Lerp(BackAt(T,A),BackAt(T,2.*PI-A),B);
                },Carbon);
        }
        else
        {
            M.Skin(35,34,[&](int J,double A){return BackAt(J/34.,A);},Hide);
            M.Patch(25,7,[&](int J,int K){
                return BackAt(FMath::Lerp(.071,.755,J/24.),PI*.5+.0175*(3-K))+X*.128;
            },Lime);
            M.Patch(21,7,[&](int J,int K){
                const double L=FMath::Lerp(.065,.95,J/20.), U=.0208*(3-K);
                return FVector(-19.+29.*(L-.52)-Sq(U)*2.,Y0+21.5*U,
                    Seat-2.81*L+3.89*Bell((L-.68)/.54)+.12);
            },Lime);
        }
        for(double Side:{-1.,1.})
        {
            for(int J=0;J<15;++J)
            {
                const auto Sew=[&](double T){return FVector(-30.84-(Mc?24.:26.)*T+3.92*Sq(.77),
                    Y0+Side*(13.5+9.7*Bell((T-.48)/.34)-5.68*Ease((T-.77)/.23))*.77,
                    FMath::Lerp(Seat-2.,Back,T));};
                M.Line(Sew(.09+.85*J/15.),Sew(.09+.85*(J+1)/15.),X,.24,Stitch);
            }
        }
    }
    inline void Vent(FMesh& M,FVector C,double Width,double Height)
    {
        RoundedPanel(M,C,1.17,Width,Height,.46,Satin,Under);
        for(int I=0;I<4;++I)
        {
            const double V=(I-1.5)*Height*.39;
            M.Line(C+FVector(-.25,-.86*Width,V),C+FVector(-.25,.86*Width,V),-X,.36,Soft);
        }
    }
    inline double McGaugeSaddle(double T,double U)
    {
        // Small molded relief under the real cluster. The screen must not
        // sit between the rim and a dash surface that hides its lower gear.
        return 1.75*Bell((T-.145)/.161)*Bell((U+.55)/.158);
    }
    inline FVector DashTop(bool Mc,double T,double U)
    {
        return {FMath::Lerp(36.,Mc?68.:67.,T)+6.25*Sq(U),U*(66.+2.*T),
            (Mc?71.:78.)+FMath::Lerp(1.23,9.41,Sat(1.6*T))+3.65*Bell((U+.53)/.28)-6.03*Sq(U)
                -(Mc&&!McLcdQaLegacy()?McGaugeSaddle(T,U):0.)};
    }
    inline void FrontTub(FMesh& M,const FSkin& S)
    {
        const bool Mc=S.Mc;
        const auto Heel=[&](double Q,double U){
            const double Width=FMath::Lerp(74.,58.,Ease((Q-53.)/50.));
            return FVector(Q,U*Width,24.45-1.26*Bell((Q-49.)/39.)+1.13*Sq(U));
        };
        // Loft caps are not the footwell floor (their outer walls also
        // cannot shield a camera sitting at positive Z on the inside).
        // This is one continuous inward-facing carpet/monocoque deck.
        Strip(M,-103.,94.,25,27,true, [&](double Q,double T){return Heel(Q,2.*T-1.);},
            Mc?FColor(39,43,47,210):Fabric);
        Strip(M,-99.,82.,21,17,true,[&](double Q,double T){
            const double U=-.902+.745*T;
            auto P=Heel(Q,U); P.Z+=.17;
            return P;
        },FColor(44,48,52,218));
        Strip(M,65.,93.,11,31,true,[&](double Q,double V){
            return Heel(Q,2.*V-1.)+Z*(.26+.95*Ease((Q-65.)/28.));
        },Mc?Matrix:Hide);
        for(double Side:{-1.,1.})
        {
            // Return the floor up into the real sill. Make the side view
            // continuous below the pedal box as the camera rotates.
            Strip(M,-97.,94.,25,10,Side>0.,[&](double Q,double T){
                const auto Foot=Heel(Q,Side);
                const auto Top=Foot+FVector(0.,Side*1.9,19.4-8.2*Ease((Q-61.)/33.));
                return FMath::Lerp(Foot,Top,T);
            },Mc?Carbon:Hide);
        }
        const auto Cowl=[&](double U) {
            // Full lower windscreen bond, with the plastic scuttle
            // slightly behind/below the exterior's rolled glazing seat.
            const auto Edge=S.Roof(S.FrontEdge,U);
            return Edge+FVector(2.1,-U*.56,-.77);
        };
        Strip(M,0.,1.,18,36,true,[&](double T,double V){
            const double U=2.*V-1.;
            const auto A=DashTop(Mc,.845,U);
            const auto B=Cowl(U);
            const double Q=FMath::Lerp(A.X,B.X,T);
            const auto Below=S.Point(Q,U*.59,1.);
            auto P=FMath::Lerp(A-Z*.10,B,T);
            // Match close to the exterior glass bond, but never poke
            // through the bonnet at its low central drop-away.
            P.Z=FMath::Lerp(P.Z,FMath::Min(P.Z,Below.Z-.64),Ease(T/.28));
            return P;
        },Mc?FColor(24,27,32,200):FColor(30,33,35,190));
        Strip(M,0.,1.,11,36,true,[&](double T,double V){
            const double U=2.*V-1.;
            const auto B=Cowl(U);
            const auto A=Heel(Mc?89.:73.5,U);
            return FMath::Lerp(A,B,T)-X*.14*FMath::Sin(PI*T);
        },Mc?Carbon:Hide);
        for(double Side:{-1.,1.})
        {
            for(int J=0;J<6;++J)
            {
                const auto A=DashTop(Mc,.89,Side*(.28+.07*J));
                const auto B=Cowl(Side*(.28+.07*J));
                const auto C=FMath::Lerp(A,B,.43);
                M.Line(C-Y*1.68,C+Y*1.68,Z,.31,Under);
            }
        }
    }
    inline void CentreGlass(FMesh& M,FVector C,double Width,double Height,double Slope,double Yaw,bool Mc)
    {
        const auto At=[&](double U,double V,double D) {
            return C+FVector(D+V*Slope+U*Yaw,U,V);
        };
        const auto Corners=[&](double A,double R,double D) {
            return At(R*Width*FMesh::Round(FMath::Cos(A),Mc?.20:.16),
                R*Height*FMesh::Round(FMath::Sin(A),Mc?.24:.16),D);
        };
        // Comparable to the reference's thin automotive LCD bezel, rather
        // than a rounded tablet enclosure protruding in front of the dash.
        M.Patch(4,52,[&](int J,int K){
            const double D[]={2.2,.68,.25,.13}, R[]={1.001,1.006,.989,.952};
            return Corners(-2.*PI*K/52.,R[J],D[J]);
        },Mc?Carbon:Matrix,true);
        M.Patch(3,52,[&](int J,int K){
            return Corners(-2.*PI*K/52.,J==0?.955:J==1?.937:.001,.133-J*.011);
        },Screen,true);
        if(Mc)
        {
            for(int I=0;I<4;++I) for(int K=0;K<2;++K)
            {
                const auto A=At(-.72*Width+K*.47*Width,.63*Height-I*1.09,.05);
                M.Line(A,A+FVector(.205*.10,(K?.17:.25)*Width,0.),-X,.22,I==0?Pixel:Blue);
            }
        }
    }
    inline void CentreBinnacle(FMesh& M,bool Mc,FVector Panel)
    {
        const auto At=[&](double T,double U,double Depth){
            const double Half=Mc?FMath::Lerp(8.0,11.67,FMath::Sin(PI*T*.5)):FMath::Lerp(11.65,16.,FMath::Sin(PI*T*.5));
            const double X0=Mc?FMath::Lerp(21.,Panel.X+2.5,T):FMath::Lerp(8.,Panel.X+2.4,T);
            const double Z0=Mc?FMath::Lerp(55.1,Panel.Z-4.3,T):FMath::Lerp(62.6,Panel.Z-4.7,T);
            return FVector(X0+Depth+4.06*Sq(U)*T,Panel.Y+U*Half,Z0-.85*Sq(U));
        };
        // One integrated console spine and return into the dash. The rim
        // meets the LCD casing; the visible end starts underneath the glass.
        M.Patch(23,17,[&](int J,int K){return At((22-J)/22.,2.*K/16.-1.,0.);},Mc?Carbon:Hide);
        for(double Side:{-1.,1.})
        {
            M.Patch(23,9,[&](int J,int K){
                const double T=(Side>0.?22-J:J)/22., U=K/8.;
                return At(T,Side,2.27*U)-Z*5.11*U;
            },Mc?Carbon:Matrix);
            if(!Mc) for(int I=0;I<23;++I)
            {
                const auto A=At(I/23.,Side*.959,.08)+Z*.08;
                const auto B=At((I+1)/23.,Side*.959,.08)+Z*.08;
                M.Line(A,B,Z,.27,Satin);
            }
        }
    }
    inline void Cabin(FMesh& M,const FSkin& S)
    {
        const bool Mc=S.Mc;
        const double Z0=Mc?71.:78.;
        FrontTub(M,S);
        M.Loft({{-92.,57.,23.,26.},{-66.,68.,23.,26.},{-12.,70.,22.,25.},
            {29.,69.,21.,24.},{68.,58.,21.,26.}},Fabric,.87,24);
        // Tapered dash core above open footwells; intact shallow windscreen
        // shelf is set aft of the scuttle rather than clipping through it.
        M.Patch(21,39,[&](int J,int K){
            const double T=(20-J)/20., U=2.*K/38.-1.;
            return DashTop(Mc,T,U); // Tapered lower boundary follows this press.
        },Soft);
        M.Patch(14,39,[&](int J,int K){
            const double T=J/13.,U=2.*K/38.-1.;
            const double UZ=3.65*Bell((U+.53)/.28)-6.03*Sq(U);
            return FVector(36.+6.25*Sq(U)+Ease(T)*9.8,U*66.,Z0+1.23+UZ-16.*T
                -(Mc&&!McLcdQaLegacy()?McGaugeSaddle(0.,U)*(1.-Ease(T)):0.));
        },Hide);
        for(double Side:{-1.,1.})
        {
            // The pull, sill, speaker and door inner skin share a coherent
            // lower and upper boundary. It is not a floating trim strip.
            M.Patch(14,39,[&](int J,int K){
                const double T=J/13., U=(Side>0.?38-K:K)/38.;
                const double Q=FMath::Lerp(-74.,56.,U);
                const double Top=FMath::Min(S.Station(Q).Belt-2.82,Mc?77.:82.)+1.3*Bell((Q-18.)/27.);
                return FVector(Q,Side*(69.5-3.52*Bell((T-.53)/.17)+4.49*Sq(T)),FMath::Lerp(23.,Top,T));
            },Mc?Carbon:Hide);
            M.Rod({-25.,Side*67.,62.},{19.,Side*68.2,67.5},1.22,Mc?Soft:Satin,14,1.36);
            M.Oval({32.,Side*70.,43.},{7.65,1.4,6.6},Under,20);
            for(int J=0;J<6;++J)
                M.Line({30.-.57*J,Side*68.72,40.5+.8*J},
                    {35.+.39*J,Side*68.72,40.5+.8*J},-Y*Side,.33,Matrix);
            Chair(M,Mc,Side*37.);
        }
        if(Mc)
        {
            // The forward carbon tub, rear wall, two detached screens,
            // low console spine and high driver orientated secondary display.
            M.Loft({{-97.,58.,24.,88.8},{-91.,61.,24.,90.1},{-85.,59.,24.,86.}},Carbon,.95,24);
            M.Loft({{-65.,8.1,24.,55.2},{-27.,9.7,23.,53.4},{11.,10.2,23.,53.8},
                {34.,12.7,23.,60.},{52.,17.2,25.,65.}},Carbon,.56,24);
            // Keep the full rear case aft of the closest dash surface at X=36 cm.
            const FVector Centre(29.5,-1.3,74.7);
            CentreBinnacle(M,true,Centre);
            CentreGlass(M,Centre,11.32,6.37,.245,.13,true);
            Vent(M,{45.,21.,72.5},13.1,1.68);
            Vent(M,{43.,-57.,72.1},5.8,1.31);
            M.Rod({5.,.15,53.3},{5.,.15,56.3},3.48,Steel,34);
            M.Rod({5.,.15,56.15},{5.,.15,57.12},3.12,Screen,30);
            for(double Q:{-4.1,-12.1})
                M.Oval({Q,.0,54.8},{2.34,3.11,.74},Satin,18);
        }
        else
        {
            // A genuine 2+2 cabin. Keep the high GT buttresses on the sides
            // while leaving knee and heel room behind the front chairs.
            for(double Y0:{-33.,33.})
            {
                HeroRoad::Cushion(M,Y0,-111.,42.,19.7,18.,true);
                M.Oval({-130.,Y0,62.5},{10.7,21.2,26.4},Hide,24);
                M.Oval({-138.,Y0,87.4},{5.5,11.9,7.5},Soft,20);
            }
            M.Loft({{-145.,57.,22.,30.},{-119.,56.,22.,25.},{-87.,58.,22.,24.}},Fabric,.91,26);
            M.Loft({{-87.,10.,25.,59.},{-48.,12.4,23.,61.},{-22.,12.9,23.,60.9},
                {-8.,11.83,23.,59.6},{6.,11.95,24.,55.85}},Hide,.52,24);
            DbWaterfall(M);
            Vent(M,{42.0,57.4,78.05},5.95,2.75);
            Vent(M,{41.7,-59.5,78.8},4.27,3.35);
            const FVector Touch=DbWaterPoint(.091,.5);
            M.Rod(Touch-Z*.57,Touch+Z*.35,4.77,Satin,26);
            M.Oval(Touch+Z*.42,{4.14,4.14,.60},Under,26);
        }
        const auto G=Gauge(Mc);
        if(Mc&&!McLcdQaLegacy()) Mc20InstrumentBrow(M,G);
        else RoundedPanel(M,G,6.2,Mc?11.47:14.1,Mc?6.15:6.8,.55,Under,Screen);
        const FVector Grip=EuroDriverRig(Mc).Grip;
        M.Rod(Grip+X*2.,Grip+FVector(16.5,0.,-1.2),3.97,Black,18);
        for(int K=0;K<2;++K)
        {
            const FVector C(70.,-31.-K*13.3,27.+K*2.1);
            RoundedPanel(M,C,1.38,3.2,5.3,.85,Satin,Soft);
        }
    }
}
inline FMesh EuroSteering(bool Mc)
{
    FMesh M;
    const double R=Mc?15.65:16.25;
    for(int I=0;I<52;++I)
    {
        const auto At=[&](double K){
           const double A=2.*PI*K/52., S0=FMath::Cos(A);
           return FVector(.41*FMath::Sin(A),R*FMath::Sin(A),
               R*(S0<-.64?-.64+(S0+.64)*(Mc?.50:.82):S0));
        };
        M.Rod(At(I),At(I+1),1.46,Mc?EuroRoad::Soft:Hide,10,1.18);
    }
    for(double Side:{-1.,1.})
    {
        M.Rod({.32,Side*4.8,1.},{.22,Side*(R-1.),2.3},2.0,EuroRoad::Satin,14,1.68);
        M.Rod({.36,Side*3.,-3.2},{.24,Side*(Mc?6.61:4.98),-11.9},Mc?1.52:2.30,Carbon,14,1.57);
        M.Patch(11,7,[&](int J,int K){
            const double T=(10-J)/10.,V=K/6.;
            return FVector(1.18+T*.22,Side*(9.45+V*2.57+.57*T),FMath::Lerp(-6.,7.65,T));
        },EuroRoad::Satin);
    }
    M.Oval({-.87,0.,.56},{2.12,Mc?6.05:7.4,Mc?5.78:7.11},Hide,26);
    for(double S:{-1.,1.})
        M.Rod({-1.8,S*9.6,-1.88},{-2.15,S*10.9,-1.88},.82,Mc?Ruby:EuroRoad::Under,14);
    return M;
}
inline FMesh EuroReadout(int32 Gear,int32 RPMBand,bool Mc)
{
    FMesh M;
    const int32 Bits[]={63,6,91,79,102,109,125,7,127,111};
    const int32 On=Bits[FMath::Clamp(Gear,0,9)];
    const FVector Location=EuroRoad::Gauge(Mc);
    const bool Styled=Mc&&!EuroRoad::McLcdQaLegacy();
    const auto At=[&](double Y0,double Z0){
        return Styled?EuroRoad::McLcdPoint(Location,Y0,Z0,-.78):Location+FVector(-.41,Y0,Z0);
    };
    const auto Glyph=[&](int Mask,double A,double B,double C,double D){
        const double CentreRise=Styled?-.80:0.;
        M.Line(At(A,B+CentreRise),At(C,D+CentreRise),-X,Styled?.31:.25,On&Mask?Pixel:Screen);
    };
    Glyph(1,-.97,1.87,.97,1.87);Glyph(2,.97,1.87,.97,0.);Glyph(4,.97,0.,.97,-1.87);
    Glyph(8,.97,-1.87,-.97,-1.87);Glyph(16,-.97,-1.87,-.97,0.);
    Glyph(32,-.97,0.,-.97,1.87);Glyph(64,-.97,0.,.97,0.);
    if(Styled)
    {
        // OEM-style horizontal rev ruler above the existing live gear.
        // These are the same Gear/RPMBand inputs and same dynamic mesh;
        // the lower screen shows no fabricated lap, speed or performance data.
        constexpr FColor Ruler(65,87,103,160),TickDark(48,62,75,165);
        const auto RevTop=[](double U){ return 1.66+1.11*(1.-Sq(U/6.48)); };
        for(int K=0;K<18;++K)
        {
            const double U=-6.39+12.78*K/17., D=12.78/17.;
            const bool Major=K%3==0;
            const double Top=RevTop(U),Base=Top-.96;
            if(K<17) M.Line(At(U,Base-.16),At(U+D,RevTop(U+D)-1.12),-X,.19,Ruler);
            M.Line(At(U,Base),At(U,Major?Top:Top-.25),-X,Major?.295:.224,
                RPMBand>K?(K>14?Gold:Pixel):(Major?Ruler:TickDark));
        }
        return M;
    }
    for(int K=0;K<18;++K)
    {
        const double A=K/17.,T=PI*(-.683+1.366*A);
        M.Line(Mc?At(-8.6+17.2*A,3.8):At(5.65*FMath::Sin(T),4.47*FMath::Cos(T)),
            Mc?At(-8.6+17.2*A,4.8):At(6.10*FMath::Sin(T),5.16*FMath::Cos(T)),-X,.39,
            RPMBand>K?(K>14?Gold:Pixel):EuroRoad::Matrix);
    }
    return M;
}
