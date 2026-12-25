#pragma once
// Cabin, controls and running gear of the road cars added after the MC20.
// Included in RoadArt after RoadDb11Mc20Art.h, whose cabin primitives it uses.
// Cm in axle-centred UE coordinates. The Ferrari cabin follows the published
// layout of the 296 GTB; it was not measured from photographs.
namespace Add4Road
{
    using namespace EuroRoad;
    inline const FColor Thread(176,30,36,160), Yellow(247,205,24,96), Machined(196,202,208,122), SpokeDark(44,47,52,126);
    inline FVector DashAt(double T,double U) { return DashTop(true,T,U); }
    inline FVector FerrariGauge() { return {45.,-37.,80.}; }

    // Seat with an unbroken back; the MC20's shell has harness holes.
    inline void Seat(FMesh& M,double Y0,FColor Stitched)
    {
        constexpr double Base=34.,Head=94.;
        HeroRoad::Cushion(M,Y0,-19.,Base,21.5,29.,false);
        const auto Spread=[](double T){return 13.6+9.4*Bell((T-.46)/.34)-6.2*Ease((T-.77)/.23);};
        const auto BackAt=[&](double T,double A){
            const double Side=FMesh::Round(FMath::Cos(A),.60), Depth=FMesh::Round(FMath::Sin(A),.72);
            return FVector(-36.-24.*T+(4.4+3.5*Bell((T-.45)/.32)*Sq(Side))*Depth+4.4*Sq(Side),
                Y0+Side*Spread(T),FMath::Lerp(Base-2.,Head,T));
        };
        M.Skin(35,34,[&](int J,double A){return BackAt(J/34.,A);},Hide);
        // Ribbed centre panel between two stitched bolster seams.
        for(int K=0;K<6;++K)
            M.Line(BackAt(.14+.085*K,PI*.5+.52)+X*.2,BackAt(.14+.085*K,PI*.5-.52)+X*.2,X,.3,Under);
        for(double S:{-1.,1.}) for(int J=0;J<15;++J)
            M.Line(BackAt(.09+.045*J,PI*.5+S*.66)+X*.2,BackAt(.09+.045*(J+.7),PI*.5+S*.66)+X*.2,X,.24,Stitched);
    }

    inline void FerrariCabin(FMesh& M)
    {
        const FSkin S(true);
        FrontTub(M,S);
        // The windscreen foot lies further forward than on the MC20.
        Strip(M,94.,127.,8,31,true,[&](double Q,double T){
            const double U=2.*T-1.;
            return FVector(Q-9.*Sq(U),U*71.,81.4-.075*(Q-94.)-2.6*Sq(U));
        },FColor(24,27,32,200));
        M.Loft({{-92.,57.,23.,26.},{-66.,68.,23.,26.},{-12.,70.,22.,25.},
            {29.,69.,21.,24.},{68.,58.,21.,26.}},Fabric,.87,24);
        M.Patch(21,39,[&](int J,int K){return DashAt((20-J)/20.,2.*K/38.-1.);},FColor(37,39,42,202));
        const auto Face=[&](double T,double U){
            const double Rise=3.65*Bell((U+.53)/.28)-6.03*Sq(U);
            return FVector(36.+6.25*Sq(U)+Ease(T)*9.8,U*66.,72.23+Rise-16.*T);
        };
        M.Patch(14,39,[&](int J,int K){return Face(J/13.,2.*K/38.-1.);},Hide);
        for(int K=0;K<44;++K) // stitched seam along the dash roll
            M.Line(Face(.06,-.96+K*.0436)-X*.12,Face(.06,-.96+(K+.65)*.0436)-X*.12,-X,.24,Thread);
        // Bright spear under the passenger display.
        for(int K=0;K<12;++K) M.Rod(Face(.24,.17+.062*K)-X*.35,Face(.24,.17+.062*(K+1))-X*.35,.42,Satin,8);
        RoundedPanel(M,{37.6,38.,72.9},1.6,13.2,2.55,.42,Under,Screen);
        for(double Y0:{-60.5,-14.5,16.,59.}) Vent(M,Face(.40,Y0/66.)-X*1.35,5.1,1.75);
        for(double Side:{-1.,1.})
        {
            M.Patch(14,39,[&](int J,int K){
                const double T=J/13., U=(Side>0.?38-K:K)/38.;
                const double Q=FMath::Lerp(-74.,56.,U);
                const double Top=FMath::Min(S.Station(Q).Belt-2.82,77.)+1.3*Bell((Q-18.)/27.);
                return FVector(Q,Side*(69.5-3.52*Bell((T-.53)/.17)+4.49*Sq(T)),FMath::Lerp(23.,Top,T));
            },Hide);
            for(int K=0;K<30;++K)
                M.Line({-60.+3.4*K,Side*66.6,58.3+.045*K},{-57.8+3.4*K,Side*66.6,58.33+.045*K},-Y*Side,.24,Thread);
            M.Rod({-25.,Side*67.,62.},{19.,Side*68.2,67.5},1.22,Satin,14,1.36);
            M.Oval({32.,Side*70.,43.},{7.65,1.4,6.6},Under,20);
            for(int J=0;J<6;++J)
                M.Line({30.-.57*J,Side*68.72,40.5+.8*J},{35.+.39*J,Side*68.72,40.5+.8*J},-Y*Side,.33,Matrix);
            Seat(M,Side*37.,Thread);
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
        const FVector Grip(22.,-37.,72.5);
        M.Rod(Grip+X*2.,Grip+FVector(16.5,0.,-1.2),3.97,Black,18);
        for(int K=0;K<2;++K) RoundedPanel(M,{70.,-31.-K*13.3,27.+K*2.1},1.38,3.2,5.3,.85,Satin,Soft);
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

    inline FMesh FerrariReadout(int32 Gear,int32 RPMBand)
    {
        FMesh M;
        const int32 Bits[]={84,6,91,79,102,109,125,7,127,111};
        const int32 On=Bits[FMath::Clamp(Gear,0,9)];
        const auto At=[&](double Y0,double Z0){return FerrariGauge()+FVector(-.55,Y0,Z0);};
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
            M.Line(Dial(A-7.,4.75),Dial(A+7.,4.75),-X,.16,K>15?Hot:Yellow);
        }
        // Side pages: route map left, hybrid state right. They do not change.
        for(double Side:{-1.,1.}) for(int K=0;K<4;++K)
            M.Line(At(Side*7.6,2.5-1.6*K),At(Side*(12.6-K%2*1.7),2.5-1.6*K),-X,.26,K?EuroRoad::Blue:Pixel);
        return M;
    }
}

inline bool IsAdd4(int32 Family) { return Family>=RoadSportRoster::Ferrari; }
inline FHeroDriverPose Add4DriverRig(int32) { return {{22.,-37.,72.5},{-36.,-37.,99.},{-14.,-37.,57.},18.5}; }
inline FMesh Add4Steering(int32) { return Add4Road::FerrariSteering(); }
inline FMesh Add4Readout(int32 Gear,int32 RPMBand,int32) { return Add4Road::FerrariReadout(Gear,RPMBand); }
inline void Add4View(int32 Family,bool bPassenger,FVector& Eye,FVector& Target)
{
    Eye=Add4DriverRig(Family).Helmet+FVector(5.2,bPassenger?74.:0.,.36);
    Target={320.,bPassenger?27.:Eye.Y,60.};
}

struct FAdd4Axle
{
    bool Front;
    double Side,R,W;
    FAdd4Axle(int32,bool IsFront,double S):Front(IsFront),Side(S),R(Front?33.975:36.075),W(Front?12.25:15.25){}
    static FVector Rad(double T) { return {FMath::Sin(T),0.,FMath::Cos(T)}; }
    FMesh RollingMesh() const
    {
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
    FMesh BrakeCaliper() const
    {
        FMesh M;
        const double Rot=Front?19.3:17.6,A=Front?-1.42:1.62,Half=Front?.52:.46;
        M.Skin(18,18,[&](int J,double P){
            const double T=J/17., L=FMath::Lerp(-Half,Half,T), Top=.62+.38*FMath::Sin(PI*T);
            return Rad(A+L)*(Rot-1.1+Top*3.0*FMesh::Round(FMath::Cos(P),.55))+
                Y*Side*(W-7.74+Top*3.6*FMesh::Round(FMath::Sin(P),.63));
        },Add4Road::Yellow);
        return M;
    }
};
