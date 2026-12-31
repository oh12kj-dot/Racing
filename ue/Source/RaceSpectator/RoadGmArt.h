#pragma once

// Included inside RoadArt. Positive X is forward. Coordinates are cm from the
// axle midpoint and the road plane, not from the exterior bounding box.
struct FGmRoadRig
{
    FVector Helmet,Grip,Selector,EyeDriver,EyePassenger,Shoulder;
    double RimHalf;
};
inline FGmRoadRig GmRoadRig(bool Zr)
{
    if(Zr) return {{-31.,-35.,101.},{16.,-35.,77.},{-1.,-10.,67.},
        {-18.,-35.,103.},{-20.,35.,103.},{-29.,-35.,78.},15.2};
    return {{-48.,-37.,110.},{2.,-37.,83.},{-1.,1.,67.},
        {-34.,-37.,111.},{-36.,37.,111.},{-45.,-37.,85.},16.1};
}

struct FGmRoadCoach
{
    const bool Zr;
    const FColor Paint;
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos;
    explicit FGmRoadCoach(bool bZr,FColor Tint):Zr(bZr),Paint(Tint) {}
    struct Station { double X,W,H; };
    const double Axle=Zr?136.15:140.55;
    const double Nose=Zr?231.7:239.2;
    const double Tail=Zr?240.5:244.0;
    double Bottom() const {return Zr?13.:15.;}
    // Waist stations are independent from the glasshouse and arch cuts.
    // Narrower door section, aft swell and low swept front are specific to C8.
    Station Body(double Q) const
    {
        // Rear deck/tail raised to the C8 side photos (2026-12-20): the
        // spoiler base sits at ~0.83 of roof height, ~100 cm, not 87.
        // Front fender crest ~0.73 of roof (~89 cm) from a low-camera side
        // photo; a high-camera true side read 95, so 87 is the station value.
        constexpr Station C8[]={{-240.5,97.8,99.},{-215,98.4,100.5},{-175,100.4,101.},
            {-136.15,101.25,100.5},{-116,101.0,96.5},{-79,96.7,86.},{-45,92.7,80.},
            {3,91.,79.},{45,91.1,78.},{75,92.5,77.},{107,95.0,83.},{136.15,97.0,87.},
            {163,96.1,85.},{186,95.,80.},{210,93.5,73.},{231.7,92.2,67.}};
        constexpr Station ZL[]={{-244,94.0,99.},{-221,95.10,99.},{-176,95.20,99.},
            {-140.55,95.25,101.},{-102,95.21,99.},{-64,93.,93.},{-22,91.6,92.},
            {32,91.6,93.},{70,92.9,94.},{102,94.8,94.5},{140.55,95.20,95.},
            {176,95.12,92.4},{204,93.8,88.8},{239.2,92.9,82.}};
        const Station* S=Zr?C8:ZL;
        const int L=Zr?UE_ARRAY_COUNT(C8):UE_ARRAY_COUNT(ZL);
        int I=1; while(I<L-1 && Q>S[I].X) ++I;
        const double A=S[I-1].X,B=S[I].X,T=Sat((Q-A)/(B-A));
        auto Blend=[&](double Station::*V) {
            const Station& P=S[FMath::Max(0,I-2)],&N0=S[FMath::Min(L-1,I+1)];
            const double A0=S[I-1].*V,B0=S[I].*V;
            const double DA=(B0-P.*V)/(B-P.X),DB=(N0.*V-A0)/(N0.X-A);
            return (2*T*T*T-3*T*T+1)*A0+(T*T*T-2*T*T+T)*DA*(B-A)
                 +(-2*T*T*T+3*T*T)*B0+(T*T*T-T*T)*DB*(B-A);
        };
        return {Q,Blend(&Station::W),Blend(&Station::H)};
    }
    double DeckZ(double Q,double U) const
    {
        const bool Front=Q>28.;
        const double A=FMath::Abs(U),V=Body(Q).H;
        const double Arch=Bell((Q-Axle)/59.)+Bell((Q+Axle)/57.);
        const double Hood=Zr ? -3.6*Bell(A/.52)*Bell((Q-155.)/61.)
                             : 3.1*Bell(A/.45)*Bell((Q-138.)/80.);
        return V-4.3*Sq(Sq(A))+(Zr?4.4:1.8)*Arch*Bell((A-.82)/.22)
            +(Front?Hood:0.);
    }
    // Camaro's fascia is a swept three-dimensional press. The headlamp
    // eyes run back toward the front wheels; the black insert is not a flat
    // transverse board. Keep all draw outside the fender lip at X=177.35.
    static double CamaroFormRun(double Q)
    {
        constexpr double Corner=.120;
        const double T=Sat((Q-178.2)/61.0);
        if(T<Corner) return Sq(T)/(2.*Corner*(1.-Corner));
        if(T>1.-Corner) return 1.-Sq(1.-T)/(2.*Corner*(1.-Corner));
        return (T-.5*Corner)/(1.-Corner);
    }
    static double CamaroFrontTuck(double U,double V)
    {
        const double A=FMath::Abs(U), Shoulder=Ease((A-.29)/.63);
        const double Deck=Ease((V-.53)/.21);
        // The rail around the lower mouth projects forward of the outboard
        // cooler surround on the 1LE. The previous symmetric axial width fit
        // left the nearest rail too far back when seen from the drivers side.
        // Form it in the sheet used by the painted body, border and throat.
        const double MouthRail=2.5*Ease((A-.38)/.19)*Ease((.714-A)/.082)
            *Ease((V-.107)/.17)*Ease((.716-V)/.12);
        return Shoulder*(36.4*Deck+26.5*(1.-Deck)*Ease(V/.19)
                       +.95*Ease((.29-V)/.23))-MouthRail;
    }
    FVector Skin(double Q,double U,double V) const
    {
        // The face, wing and bonnet are samples of the same rounded end
        // volume. A flat face joined to the deck at a hard normal change
        // read as one wide horizontal glued seam, especially in daylight.
        const FPress Die=Zr?FPress{20.8,19.2,.206,.109,.145}:FPress{15.7,18.6,.157,.095,.143};
        RollEdge(Q>0.?Nose:Tail,Die,.061,Q,U,V);
        const Station F=Body(Q);
        const double A=FMath::Abs(U),T=FMath::Abs(Q);
        const bool Front=Q>0.;
        const double End=Front?Nose:Tail, E=Ease((T-Axle-36.)/(End-Axle-36.));
        const double Roll=(Front?(Zr?24.:13.):(Zr?24.5:20.8))*Sq(Sq(A))
            +3.*Sq(V-.59)+4.*Bell((A-.9)/.25)*Sq(1.-V);
        const double Shoulder=Bell(Q/(Zr?95.:118.))*(
            -2.5*Bell((V-.44)/.27)+2.0*Bell((V-.14)/.14));
        // The rear end is a drawn buck with a shoulder, licence well and
        // turned undertray, not an extruded square wall across the width.
        // Using one formed skin keeps fascia, sides and fitted modules joined.
        const double Bay=Front?0.:(Zr?6.0:4.8)*Ease((.407-A)/.105)*
            Ease((V-.432)/.095)*Ease((.744-V)/.079);
        const double Tray=Front?0.:(Zr?6.6:5.9)*Sq(1.-V)*(.86+.14*A)
            +(Zr?1.4:1.9)*Bell((V-.391)/.075)*Bell((A-.63)/.24);
        const double Rise=Front?0.:E*(Zr?.031:.015)*(1.-Sq(A))*
            Bell((V-.37)/.20)*Ease(V/.27)*Ease((1.-V)/.47);
        const double Tuck=Front?0.:E*(Zr?5.7:5.1)*Sq(A)*Sq(1.-V);
        const double Side=F.W-5.*Sq(1.-V)+Shoulder*Sq(A)-Tuck;
        const double CamDraw=(!Zr && Front)?CamaroFormRun(Q)*CamaroFrontTuck(U,V)
            -2.45*Ease((Q-181.)/52.)*Bell((V-.734)/.063)*(1.-.4*Ease((A-.65)/.35)):0.;
        return {Q-FMath::Sign(Q)*E*(Roll+Bay+Tray)-CamDraw,U*Side,
            FMath::Lerp(Bottom(),DeckZ(Q,U),V+Rise)};
    }
    // Camaro roof and rear-glass buck were fitted together to the same
    // exact manual VIN side and independent front 3Q; do not peg the roof
    // or side windows to a copied flat half-width. Corvette stays frozen.
    const double FrontFoot=Zr?94.:62.;
    const double RearFoot=Zr?-151.:-169.7;
    const double FrontRoof=Zr?23.:10.;
    const double RearRoof=Zr?-53.:-86.;
    const double Roof=Zr?122.62:131.35;
    const double RoofW=Zr?57.2:59.7;
    FVector GlassPlane(bool Front,double T,double U) const
    {
        const double Q=Front?FrontFoot:RearFoot;
        const double Up=Front?FrontRoof:RearRoof;
        const double H=BeltWidth(Front);
        const auto Base=Skin(Q,U*H/Body(Q).W,1.);
        const double A=Sq(U);
        return {FMath::Lerp(Base.X,Up,T)+(Front?3.5:-3.)*(1.-A)*4.*T*(1.-T),
            FMath::Lerp(Base.Y,U*RoofW,T)+1.60*U*4.*T*(1.-T),
            FMath::Lerp(Base.Z,Roof-3.3*A,T)+3.44*(1.-.49*A)*4.*T*(1.-T)};
    }
    double BeltWidth(bool F) const {return F?(Zr?72.4:76.8):(Zr?73.0:71.9);}
    void DoorCards()
    {
        for(double S:{-1.,1.})
        {
            // Upholstered door case with upper sill, sculpted hand rest,
            // silver pull and perforated forward speaker insert.
            M.Loft({{-88.,3.3,35.,69.,S*77.},{-64.,5.,30.,76.,S*77.},{-17.,7.,31.,77.,S*77.},
                {31.,6.4,31.,77.,S*78.},{60.,3.1,38.,77.,S*76.}},Hide,.61,18);
            M.Loft({{-60.,2.7,54.,60.,S*71.},{-21.,4.9,53.,62.,S*70.},{16.,5.,54.,65.,S*70.},
                {42.,2.2,60.,65.,S*73.}},Fabric,.65,17);
            M.Rod({16.,S*67.,64.},{38.,S*71.5,68.},.79,Steel,10,.53);
            M.Oval({43.,S*70.8,50.},{11.6,1.1,9.0},Black,23);
            for(int J=-3;J<=3;++J) for(int K=-3;K<=3;++K)
                if(J*J+K*K<14) M.Oval({43.+2.66*K,S*70.,50.+2.2*J},{.17,.16,.17},Steel,6);
        }
    }
    void AppendRearCabin()
{
        // Engine must not invade the C8 two-seat compartment. The two
        // plenums are visible beneath the split hatch, aft of the bulkhead.
        if(Zr)
        {
            M.Loft({{-153.,38.,37.,75.},{-124.,45.,33.,81.},{-102.,42.,39.,78.},{-97.,37.,45.,74.}},Black,.57,26);
            for(double S:{-1.,1.})
            {
                M.Loft({{-148.,8.,72.,80.,S*18.},{-129.,10.5,73.,84.,S*18.},{-102.,9.,73.,80.,S*18.}},Steel,.58,18);
                M.Rod({-109.,S*32.,69.},{-146.,S*38.,71.},3.42,Carbon,13);
            }
        }
        else
        {
            // Small +2 seats behind Camaro's front Recaros.
            for(double S:{-1.,1.})
            {
                M.Loft({{-139.,21.,34.,44.,S*32.},{-124.,22.,34.,45.,S*32.},
                    {-102.,19.,34.,46.,S*32.}},Fabric,.62,19);
                M.Pad({-135.,S*32.,57.},{6.8,18.8,15.},Hide);
            }
        }
}

    void Cabin(FMesh* Pedals=nullptr,FMesh* DriverSeat=nullptr)
    {
        DoorCards();
        const double F=Zr?55.:46.,R=Zr?-94.:-118.;
        const auto Rig=GmRoadRig(Zr);
        // Put a continuous carpeted floor, forward toe wall and upper cowl
        // behind the dash. The dark lower cut must reveal cabin, not asphalt.
        const double Toe=FrontFoot+1.;
        M.Patch(13,29,[&](int J,int K){
            const double T=J/12.,U=K/14.-1.;
            return FVector(FMath::Lerp(Toe,R-3.,T),U*(73.0+2.*Bell((T-.53)/.34)),
                25.6+2.4*Sq(U)+.42*Ease((T-.65)/.35));
        },Fabric);
        M.Patch(13,29,[&](int J,int K){
            const double T=J/12.,U=1.-K/14.;
            return FVector(Toe+1.7*Sq(U)*T,75.*U,25.+(DeckZ(FrontFoot,U*.78)-25.1)*T);
        },Black);
        for(double S:{-1.,1.}) M.Patch(13,31,[&](int J,int K){
            const double U=(S>0.?K:30-K)/30.;
            const double Q=FMath::Lerp(R-3.,Toe,U);
            return FVector(Q,S*(74.+3.6*J/12.),26.+J/12.*(DeckZ(Q,S*.83)-26.));
        },Fabric);
        M.Loft({{R-3.,71.,25.,68.},{R+4.,74.,25.,73.},{R+9.,74.,26.,71.}},Black,.62,23);

        // The flutes of the ZR1 bonnet are hollow and hang 6 cm below its skin. The dash stops 25 cm short of
        // the bonnet's rear edge, so from the seats one looked down that gap at their roots. Close it.
        if(Zr) M.Patch(7,33,[&](int J,int K){
            const double T=J/6.,V=1.-K/16.,W=62.*FMath::Abs(V);
            const double Under=FMath::GetMappedRangeValueClamped(FVector2D(15.,62.),FVector2D(83.4,78.0),W);
            return FVector(FMath::Lerp(90.,122.,T),62.*V,FMath::Lerp(78.4,Under,Ease(T)));
        },Black);

        // Contoured upper dash: sweep the passenger shelf backwards only
        // near the side register. Keep the cluster brow separate from both
        // the center stack and the windscreen gasket.
        auto DashAt=[&](double T,double U) {
            const double Y0=73.*U;
            const double Rear=F-13.-(Zr?3.4:5.2)*Bell((U-.66)/.39)
                +(Zr?1.5:2.8)*Bell((U+.48)/.26);
            const double Head=FMath::Lerp(Rear,FrontFoot+1.,T);
            const double Z0=(Zr?84.:89.)+3.9*Bell((U+.48)/.24)-2.2*Sq(U);
            const double Edge=GlassPlane(true,0.,.93*U).Z-.48;
            return FVector(Head,Y0,FMath::Lerp(Z0,Edge,T)+1.4*FMath::Sin(UE_DOUBLE_PI*T));
        };
        M.Patch(21,37,[&](int J,int K){return DashAt(1.-J/20.,K/18.-1.);},FColor(54,57,61,177));
        M.Patch(13,37,[&](int J,int K){
            const double T=J/12.; const auto A=DashAt(0.,K/18.-1.);
            return A+FVector(4.*T+2.*Sq(T),0.,-T*(Zr?24.:23.));
        },Hide);
        for(int J=0;J<28;++J)
        {
            const double U=.12+.78*J/28.,V=.12+.78*(J+1)/28.;
            const auto A=DashAt(.014,U)-Z*3.8, B=DashAt(.014,V)-Z*3.8;
            M.Line(A-X*.41,B-X*.41,-X,.31,Steel);
        }
        for(double S:{-1.,1.})
        {
            const double Y0=Rig.Grip.Y*S;
            const double Hip=Zr?-50.:-60.;
            FMesh& Bottom=(Y0<0.&&DriverSeat)?DriverSeat[0]:M;
            FMesh& Back=(Y0<0.&&DriverSeat)?DriverSeat[1]:M;
            const FColor Side=Zr?FColor(61,36,38,193):Hide;
            Bottom.Loft({{Hip-21.,20.,32.,44.,Y0},{Hip-13.,22.8,32.,44.,Y0},{Hip+11.,23.,32.,49.,Y0},
                {Hip+31.,20.5,34.,48.,Y0},{Hip+35.,17.4,35.,44.,Y0}},Fabric,.57,24);
            Back.Skin(19,20,[&](int J,double T){
                const double V=J/18.,W=21.3-4.*V+1.8*Bell((V-.63)/.24);
                const double Y1=Y0+W*FMesh::Round(FMath::Cos(T),.67);
                return FVector(Hip-14.-18.5*V+4.4*FMesh::Round(FMath::Sin(T),.51),
                    Y1,40.+V*(Zr?52.:58.)-1.2*Sq(FMath::Cos(T)));
            },Fabric);
            for(double E:{-1.,1.})
            {
                Bottom.Rod({Hip+25.,Y0+E*18.,46.},{Hip-8.,Y0+E*20.,48.},4.09,Side,13,.78);
                Back.Rod({Hip-9.,Y0+E*20.,45.},{Hip-27.,Y0+E*16.,81.},4.2,Side,13,.88);
                Back.Line({Hip-8.,Y0+E*18.2,48.},{Hip-25.,Y0+E*15.9,80.},-X,.25,FColor(134,42,49,193));
            }
            Back.Pad({Hip-30.,Y0,Zr?94.:103.},{5.4,11.4,8.4},Side);
            M.Rod({Hip-2.,Y0-S*26.,29.},{Hip+2.,Y0-S*26.,49.},1.63,Black,10);
            M.Oval({Hip+2.,Y0-S*26.,49.},{2.3,2.01,3.17},Ruby,11);
        }
        M.Loft({{-87.,11.5,28.,49.},{-58.,12.5,28.,54.},{-19.,13.,28.,54.},
            {2.,12.,31.,59.},{22.,14.,34.,65.},{43.,16.,36.,Zr?73.:67.},{55.,13.,41.,75.}},Hide,.58,24);
        // Screen, gasket and shell are nested in their own frame coordinates.
        // X depth is monotonic so no housing can cut through the lit display.
        const FVector Info=Zr?FVector(31.,-3.5,86.):FVector(26.,.1,80.);
        const double ScreenHalfW=Zr?9.2:10.4,ScreenHalfH=Zr?5.4:5.35;
        const FVector ScreenRight(Zr?-.255:-.045,.997,0.);
        const FVector ScreenUp(Zr?.091:.239,0.,.983);
        const FVector FrontN=-FVector::CrossProduct(ScreenRight,ScreenUp).GetSafeNormal();
        const auto On=[&](double U,double V,double D){
            return Info+ScreenRight*U+ScreenUp*V+FrontN*D;
        };
        constexpr int NS=64;
        const auto Rim=[&](int K,double Trim,double Depth){
            const double A=2.*UE_DOUBLE_PI*K/NS;
            return On((ScreenHalfW+Trim)*FMesh::Round(FMath::Cos(A),.19),
                (ScreenHalfH+Trim)*FMesh::Round(FMath::Sin(A),.19),Depth);
        };
        M.Patch(5,NS,[&](int J,int K) {
            const double Tr[]={-1.0,.65,1.22,.91,.29},D[]={-4.25,-2.85,-.97,.025,.14};
            return Rim(NS-1-K,Tr[J],D[J]);
        },Black,true);
        const int SI=M.P.Num();
        M.Vertex(Info+FrontN*.12,FrontN,Screen);
        for(int K=0;K<NS;++K) M.Vertex(Rim(K,.28,.12),FrontN,Screen);
        for(int K=0;K<NS;++K) M.Tri(SI,SI+1+K,SI+1+(K+1)%NS);
        for(int J=0;J<4;++J) for(int K=0;K<5;++K)
        {
            const double U=2.78*(K-2),V=1.91*(J-1.5);
            M.Line(On(U-.56,V,.20),On(U+.56,V,.20),FrontN,.61,
                FColor(J==0?91:75,J==0?149:115,J==0?162:140,19));
        }
        for(int J=0;J<5;++J) M.Line(On(1.43*(J-2)-.37,-4.11,.20),On(1.43*(J-2)+.37,-4.11,.20),
            FrontN,.21,J==2?Pixel:Ice);
        // 2025 C8 console divides the cockpit with the sloped row of small
        // climate buttons. ZL1 uses paired round outlets and a short manual gate.
        if(Zr)
        {
            M.Loft({{-72.,2.4,48.,54.,14.},{-35.,2.8,48.,61.,14.},{1.,2.8,51.,69.,14.},
                {34.,2.5,57.,77.,14.}},Carbon,.52,16);
            for(int J=0;J<22;++J)
            {
                const double T=J/21.;
                const FVector P(-68.+101.*T,14.,54.5+22.5*T);
                M.Line(P-Y*1.22,P+Y*1.22,Z,.79,J%4==0?Pixel:Steel);
            }
            for(double J:{-2.,4.,10.}) M.Oval({J,-7.,62.4},{1.7,2.8,.85},Steel,10);
        }
        else
        {
            for(double S:{-1.,1.})
            {
                const FVector P(21.,S*5.6,72.2);
                M.Rod(P+X*4.2,P+X*.52,4.45,Black,24);
                Optics.Projector(M,P,-X,4.07);
                for(int J=-2;J<=2;++J) M.Line(P-X*.22+Z*(J*.86)-Y*2.47,
                    P-X*.22+Z*(J*.86)+Y*2.47,-X,.33,Black);
            }
            M.Oval(Rig.Selector-Z*8.5,{6.,4.4,2.8},Hide,21);
        }
        const FVector Gauge=Zr?FVector(35.8,-35.,91.):FVector(23.2,-37.,97.);
        M.Loft({{Gauge.X-.55,13.4,Gauge.Z-8.3,Gauge.Z+6.8,Gauge.Y},
            {Gauge.X+5.2,14.4,Gauge.Z-7.3,Gauge.Z+8.0,Gauge.Y},
            {Gauge.X+15.,15.1,Gauge.Z-13.,Gauge.Z+3.8,Gauge.Y}},Black,.53,25);
        M.Rod(Rig.Grip+X*1.6,Rig.Grip+X*25.+Z*3.4,3.61,Black,17,.79);
        const int PedalCount=Zr?2:3;
        for(int J=0;J<PedalCount;++J)
        {
            FMesh& Pedal=Pedals?Pedals[J+(Zr?1:0)]:M;
            const double Y0=Rig.Grip.Y+(J-.5*(PedalCount-1))*8.;
            Pedal.Rod({F+7.,Y0,47.},{F-4.1,Y0,30.},.79,Steel,8);
            Pedal.Oval({F-4.4,Y0,30.5},{1.48,2.75,J==PedalCount-1?5.1:3.4},Steel,13);
        }
        AppendRearCabin();
    }
    int32 Build(FMesh* Pedals=nullptr,FMesh* DriverSeat=nullptr)
    {
        FSculptedShell Shell;
        const auto& Form=Zr?RoadSculptData::Zr1:RoadSculptData::Camaro;
        if(!Shell.Unpack(Form,Paint,M,Glass,Stop,Optics)) return INDEX_NONE;
        PlatePos=Form.Plate;
        const int32 I=M.P.Num();
        const int32 PedalStart[3]={Pedals?Pedals[0].P.Num():0,Pedals?Pedals[1].P.Num():0,Pedals?Pedals[2].P.Num():0};
        const int32 SeatStart[2]={DriverSeat?DriverSeat[0].P.Num():0,DriverSeat?DriverSeat[1].P.Num():0};
        Cabin(Pedals,DriverSeat);
        Shell.Tuck(M,I);
        if(Pedals) for(int32 K=0;K<3;++K) Shell.Tuck(Pedals[K],PedalStart[K]);
        if(DriverSeat) for(int32 K=0;K<2;++K) Shell.Tuck(DriverSeat[K],SeatStart[K]);
        return I;
    }
};

inline FMesh GmRoadSteering(bool Zr)
{
    FMesh M;
    const double W=GmRoadRig(Zr).RimHalf;
    const double Height=Zr?14.7:16.0;
    auto Rim=[&](double A,double O=0.){
        const double V=FMath::Sin(A);
        return FVector(.11+1.22*Sq(V), (W+O)*FMesh::Round(FMath::Cos(A),Zr?.71:.91),
            FMath::Max(Zr?-.868:-.901,FMesh::Round(V,Zr?.79:.92))*(Height+O));
    };
    M.Skin(67,16,[&](int J,double T){
        const double A=2.*UE_DOUBLE_PI*J/66.;
        auto P=Rim(A,1.75*FMath::Cos(T));
        return P+X*(1.55*FMath::Sin(T));
    },Hide,false);
    for(double S:{-1.,1.})
    {
        M.Rod({0.,S*3.9,0.},{.40,S*(W-1.0),1.23},2.26,Carbon,15,.55);
        M.Line({-1.66,S*7.0,-.61},{-1.24,S*12.8,1.25},-X,.61,Steel);
        for(int J=0;J<3;++J) M.Oval({-1.70,S*(8.0+J*1.7),.44+J*.41},{.45,.54,.48},Black,9);
        M.Rod({.73,S*2.9,-2.1},{1.24,S*(Zr?8.4:5.6),-Height+1.9},1.83,Carbon,13,.56);
        if(Zr) M.Rod({2.7,S*12.,-2.4},{2.9,S*13.,5.2},1.09,Steel,11,.54);
    }
    M.Loft({{-2.70,3.8,-3.12,3.16},{-2.17,Zr?6.5:6.24,-5.8,5.7},
        {-.46,Zr?6.7:6.75,-6.51,6.02},{2.70,5.31,-5.2,4.8}},Hide,Zr?.65:.84,32);
    return M;
}

inline FMesh GmRoadReadout(int Gear,int Band,bool Zr)
{
    FMesh M;
    const FVector C=Zr?FVector(35.0,-35.,91.):FVector(22.6,-37.,97.);
    auto At=[&](double U,double V){return C+FVector(-.035*V,U,V);};
    const auto Bar=[&](double A,double B,double D,double E,double W,FColor Color){
        M.Line(At(A,B),At(D,E),-X,W,Color);
    };
    M.Patch(2,2,[&](int J,int K){return At(K?-12.4:12.4,J?5.7:-5.7);},Screen);
    // Every sampled RPM/gear has identical vertex and triangle topology.
    // UE's UpdateMeshSection changes attributes, not the index buffer.
    if(Zr)
    {
        for(int J=0;J<18;++J) {
            const double T=J/17., U=-10.8+21.6*T;
            const double V=2.1+2.3*Ease(T);
            Bar(U,V,U+.51,V+.05,1.21,J>=Band?FColor(45,58,67,113):J>14?Hot:Pixel);
        }
        for(double S:{-1.,1.}) for(int J=0;J<5;++J)
            Bar(S*6.16,-.58-.80*J,S*(9.28+.18*J),-.58-.8*J,.28,S<0?Ice:Pixel);
    }
    else
    {
        for(double S:{-1.,1.})
        {
            const double H=S*7.92;
            for(int J=0;J<=32;++J)
            {
                const double T=(-.72+1.44*J/32.)*UE_DOUBLE_PI;
                const double U=FMath::Sin(T),V=FMath::Cos(T);
                Bar(H+3.68*U,3.78*V,H+3.99*U,4.17*V,J%4?.13:.27,J>28&&S<0?Ruby:Ice);
            }
            const double T=UE_DOUBLE_PI*(-.72+1.44*Sat(Band/18.));
            Bar(H+.4*FMath::Sin(T),.4*FMath::Cos(T),H+3.65*FMath::Sin(T),3.74*FMath::Cos(T),.29,Hot);
        }
    }
    if(!Zr)
    {
        for(int K=0;K<4;++K)
        {
            const double U=(K-1.5)*2.33,V=4.26;
            for(int J=0;J<9;++J)
            {
                const double A=UE_DOUBLE_PI*(-.87+J*.204),B=A+.115;
                Bar(U+.83*FMath::Sin(A),V+.83*FMath::Cos(A),
                    U+.83*FMath::Sin(B),V+.83*FMath::Cos(B),.116,Ice);
            }
            const double T=K==0?-.43:K==1?.23:K==2?-.11:.18;
            Bar(U,V,U+.65*FMath::Sin(T),V+.63*FMath::Cos(T),.14,Hot);
        }
    }
    static constexpr int Bits[10]={84,6,91,79,102,109,125,7,127,111};
    const int V=Bits[FMath::Clamp(Gear,0,9)];
    auto Segment=[&](int Bit,double A,double B,double D,double E) {
        Bar(A,B,D,E,.35,V&Bit?Pixel:Screen);
    };
    Segment(1,-1.1,1.9,1.1,1.9); Segment(2,1.1,1.9,1.1,0.);
    Segment(4,1.1,0.,1.1,-1.9); Segment(8,-1.1,-1.9,1.1,-1.9);
    Segment(16,-1.1,-1.9,-1.1,0.); Segment(32,-1.1,0.,-1.1,1.9);
    Segment(64,-1.1,0.,1.1,0.);
    return M;
}

struct FGmRoadAxle
{
    const bool Zr,Front;
    const double Side,R,H,B,Disc;
    const FVector Axis;
    FGmRoadAxle(bool bZr,bool bFront,double Sign):Zr(bZr),Front(bFront),Side(Sign),
        R(Zr?(Front?33.65:35.295):(Front?33.28:33.88)),
        H(Zr?(Front?13.75:17.25):(Front?15.25:16.25)),
        B(Zr?(Front?25.40:26.67):24.13),
        Disc(Zr?(Front?20.:19.5):(Front?19.5:18.25)),Axis(Side*Y) {}
    static FVector Radial(double A){return X*FMath::Cos(A)+Z*FMath::Sin(A);}
    void Revolve(FMesh& M,std::initializer_list<FVector2D> Profile,FColor Tint,int N=60) const
    {
        M.Patch(int32(Profile.size()),N,[&](int J,int K){
            const auto& P=Profile.begin()[J];
            return Axis*P.X+P.Y*Radial(Side*UE_DOUBLE_PI*2.*K/N);
        },Tint,true);
    }
    FMesh RollingMesh() const
    {
        FMesh M;
        const FVector2D P[]={{-H+1.6,B+.11},{-H+.22,B+1.33},{-H+.06,R-2.7},
            {-H+.76,R-1.24},{-H+2.6,R-.10},{-H+3.0,R},{-H*.51,R},{-H*.46,R-.55},
            {-H*.40,R},{-1.35,R},{-1.08,R-.63},{1.1,R-.63},{1.39,R},
            {H*.40,R},{H*.46,R-.55},{H*.51,R},{H-3.0,R},{H-2.6,R-.10},{H-.76,R-1.24},
            {H-.06,R-2.7},{H-.22,B+1.33},{H-1.6,B+.11}};
        M.Skin(UE_ARRAY_COUNT(P),72,[&](int J,double A){return Y*P[J].X+P[J].Y*Radial(A);},Rubber,false,true);
        const FColor Rim(49,51,56,136),Sheen(74,76,80,145);
        Revolve(M,{{-H+1.4,B-.07},{-H+1.5,B-.96},{H-1.75,B-.94},{H-.82,B-.66},
            {H-.55,B-.19},{H-.7,B+.18},{H-1.56,B+.31}},Rim,72);
        Revolve(M,{{H-.69,B-.71},{H-.46,B-.33},{H-.54,B-.06}},Sheen,72);
        const double Inner=H-(Zr?8.1:8.8);
        Revolve(M,{{Inner-.48,10.2},{Inner-.45,Disc-.21},{Inner-.22,Disc},
            {Inner+.54,Disc},{Inner+.67,Disc-.25},{Inner+.67,10.2}},Steel,58);
        Revolve(M,{{Inner+.67,10.2},{Inner+1.8,8.6},{H-3.3,6.4}},Rim,30);
        Revolve(M,{{H-3.4,6.4},{H-2.5,5.8},{H-2.10,2.8},{H-2.20,.15}},Rim,36);
        for(int K=0;K<5;++K) {
            const auto Face=Axis*(H-2.27)+Radial(K*2.*UE_DOUBLE_PI/5.)*(Zr?(Front?6.0:6.5):6.0);
            M.Rod(Face-Axis*.49,Face+Axis*.21,.51,Steel,8);
        }
        for(int K=0;K<(Zr?10:5);++K) for(double S:{-1.,1.})
        {
            const double A=2.*UE_DOUBLE_PI*K/(Zr?10.:5.),Split=Zr?.155:.133;
            if(Zr && S>0.) continue;
            M.Skin(13,12,[&](int J,double T){
                const double F=J/12.,R0=FMath::Lerp(Zr?5.86:5.72,B-.55,F);
                const double Sweep=A+S*Split*Ease(F)+(Zr?.056:-.035)*F;
                const auto Rad=Radial(Sweep),Tan=Radial(Sweep+UE_DOUBLE_PI*.5);
                return Axis*(H-3.89+2.85*F*F+.60*FMath::Sin(T))
                    +Rad*R0+Tan*((Zr?.71:1.35)-.26*F)*FMath::Cos(T);
            },Rim);
        }
        return M;
    }
    FMesh BrakeCaliper() const
    {
        FMesh M;
        const double H0=H-(Zr?8.1:8.8),A=Front?2.92:.27;
        const auto At=[&](double T,double H1,double D) {
            return Radial(A+.46*T)*(Disc-4.12+4.66*H1+.95*Sq(T))+Axis*(H0+D);
        };
        const FColor C=Zr?FColor(212,172,38,128):FColor(172,31,35,109);
        M.Skin(17,16,[&](int J,double T){
            const double F=J/8.-1.;
            return At(F,.5+.5*FMesh::Round(FMath::Sin(T),.58),
                (2.25-.27*Sq(F))*FMesh::Round(FMath::Cos(T),.57));
        },C);
        for(double T:{-.52,0.,.52}) M.Rod(At(T,.57,2.0),At(T,.57,2.37),.46,Steel,9);
        return M;
    }
};
