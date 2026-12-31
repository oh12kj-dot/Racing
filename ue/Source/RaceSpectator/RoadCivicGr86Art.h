#pragma once

// Included inside RoadArt after RoadProductionDetail.h. Original badge-free
// Japanese FL5 and ZN8 geometry, axle midpoint origin, measurements in cm.
constexpr FShape CivicGr86Dimensions[]={
    {136.75,230.67,231.292,95.08,140.48,32.08,32.08, 94.,180.,29.,106.,63.,BodyBuck::Civic},
    {128.75,209.996,220.65,89.12,128.0,31.46,31.46, 77.,152.,15.,84.,56.,BodyBuck::EightSix}
};

struct FCivicGr86Coach
{
    const bool Civic;
    const FShape& D;
    const FColor Paint;
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos=FVector::ZeroVector;
    explicit FCivicGr86Coach(bool bCivic,FColor Tint)
        :Civic(bCivic),D(CivicGr86Dimensions[bCivic?0:1]),Paint(Tint) {}

    FVector Skin(double Q,double U,double V=1.) const
    {
        DressCorner(D,Civic?5:6,Q,U,V);
        const double A=FMath::Abs(Q),B=FMath::Abs(U);
        const bool Front=Q>0.;
        const double E=Front?D.Nose:D.Tail;
        const double Run=E-D.Axle-35.;
        const double Travel=Sat((A-D.Axle-35.)/Run);
        const double Over=Ease(Travel);
        // The former front/rear branch moved the rocker by 4.5 mm at Q=0.
        // With normals from the forming tangents this read as a vertical
        // dent on both doors. Blend heights as well as lateral displacement.
        const double Ahead=Ease((Q+61.)/122.);
        const double Arch=Bell((Q-D.Axle)/(Civic?51.:48.))+
                          Bell((Q+D.Axle)/(Civic?51.:48.));
        // Match the long pressed shoulder, not separate recessed rectangles
        // on individual doors. A single shallow lengthwise falloff avoids
        // bright vertical bars where the side relief used to switch in/out.
        const double Aero=Bell(Q/(Civic?111.:95.));
        const BodyBuck::FSection Loft=D.Sections.At(Q);
        const double ShoulderRadius=Front?(Civic?.218:.224):(Civic?.17:.19);
        const double Crown=Loft.Ridge*Bell((B-(Civic?.791:.764))/ShoulderRadius)
            -(Civic?6.32:5.52)*Sq(Sq(B))+(Civic?1.22:1.79)*Bell(B/.465)
            *Bell((Q-136.)/65.)*Ease((E-Q)/43.);
        // The ZN8 shoulder curls up into the short ducktail, whereas the
        // FL5 starts its long, chamfered hatch fall under the wing feet.
        const double TailRolloff=Front?0.:Civic ? 1.63*Bell((Q+212.)/16.)*(1.-Sq(B)) :
            (8.2*Bell((Q+215.2)/12.9)+2.42*Bell((Q+194.)/18.))*(1.-.87*Sq(B));
        const double Crease=Civic
            ? 1.28*Bell((V-.844+.033*Ease((Q+98.)/204.))/.056)*Aero
                +1.16*Bell((V-.171-.070*Ease((-Q-26.)/72.))/.074)*Aero
                -1.14*Bell((V-.419)/.28)*Aero
            : -1.49*Bell((V-.469+.061*Ease((Q+91.)/174.))/.236)*Aero
                +2.33*Bell((V-.151-.164*Ease((-Q-14.)/66.))/.078)*Aero
                -.64*Bell((Q-75.)/25.)*Bell((V-.645)/.32);
        // A flat belt under the Civic rear door kicks up only at the fixed
        // triangular quarterlight; the centre of the hatch stays high.
        const double ShoulderFall=(Civic?6.49:2.54)
            *Bell((Q+(Civic?161.:149.))/(Civic?32.:34.))*Ease((B-.52)/.31);
        // On the FL5 the lower rear door rises off the rocker, and the
        // return behind the front wheel catches a second, shorter highlight.
        const double SillRise=Civic?Ease((-Q-51.)/49.):0.;
        const double Flute=Civic?Ease((V-.08)/.12)*Ease((.58-V)/.13):0.;
        const double OuterReturn=Civic?
            (1.94*Bell((V-.073-.116*SillRise)/.069)-1.28*Bell((V-.043)/.042))*SillRise
            +Flute*(1.45*Bell((Q-96.-8.9*V)/4.52)-2.08*Bell((Q-87.1-13.9*V)/3.58)):0.;
        const double Y0=Loft.Span+OuterReturn
            -(Civic?6.9:6.3)*Sq(1.-V)-(Civic?2.7:4.1)*Sq(Sq(V))+Crease +
            1.14*Arch*Bell((V-.63)/.18);
        const double Advance=1.028*Travel*Travel/(Travel+.028);
        const double Roll=(Civic?8.2:12.0)*Sq(B)+(Civic?14.9:20.5)*Sq(Sq(B))
            +(Civic?4.5:6.5)*Sq(1.-V)+2.3*Sq(V);
        // Only the legacy rear stamping uses this draw. Pulling the
        // front side back a second time here inverts the upper rail.
        const double LampSweep=(Civic?5.65:7.2)*Bell((B-.86)/.23)*Bell((V-.762)/.269);
        const double FaceNatural=(Civic?5.3:4.77)*Bell((V-.61)/.21)*Bell(B/.83)
                +(Civic?3.18:3.36)*Bell((V-(Civic?.759:.682))/.041)*Bell(B/.712)
                -(Civic?2.06:2.02)*Bell((V-.457)/.082)*Bell((B-.74)/.189);
        const double Draw=Front?0.:Advance*DrawLimit(Roll+LampSweep+FaceNatural,.867*Run);
        // Longitudinal crease and hood/bumper die meet on the same parametric
        // rails, not panels with different projected positions.
        const double Lower=FMath::Lerp(Civic?12.9:13.3,Civic?12.45:13.0,Ahead);
        // A flat blade on the Civic, a high outer lamp corner on the 86.
        // A Gaussian over the lens midpoint formerly pinched both tips down.
        const double LampHeight=Front?Over*(Civic?3.78:10.83)*Ease((B-.421)/.505):0.;
        const double ApronLift=Front?0.:Over*(Civic?2.92:7.35)*Bell((B-.674)/.185)*Bell((V-.225)/.152);
        const double Height=Loft.Z+Crown+TailRolloff+LampHeight-ShoulderFall;
        const double Z0=FMath::Lerp(Lower,Height,V)+ApronLift;
        const FVector Pt=BodyBuck::JoinGlass({Q+Draw,U*Y0,Z0},
            Civic?7:8,D,Q,U,V,.889,Loft.Z,Height);
        if(!Front) return LicenseReturn(Pt,D,Civic?5:6,Over);
        // The lamp's outer point runs backwards along the fender, close to
        // the arch crown. Relax only metal ABOVE the leading arch, leaving
        // its real edge, tyre sweep, cockpit and wheelbase fixed.
        const double Band=(Civic?.025:.032)*Sq(FMath::Max(0.,Pt.Z-44.));
        const double Runout=JoinX()-Q;
        const double Free=FMath::Max(0.,Band-Runout*(.79+.21*Sat(Runout/FMath::Max(.1,Band))));
        // Carry the high coupe fender back over the arch before it
        // dissipates at the cowl. The root and the liner stay untouched.
        const double Crest=Civic?0.:4.80*Ease((Pt.Z-67.85)/3.49)*Ease((Q-80.)/57.)*Ease((B-.76)/.23);
        return Pt-X*(.74*Sq(Free)/(Free+1.5)*Ease((B-.59)/.41))+Z*Crest;
    }

    FVector Roof(double Station,double U) const
    {
        const double Q=FMath::Lerp(-D.Crown,D.Brow,Station);
        // Roll both screen headers into the roof before laying out
        // the pillars; use the same corner samples at every junction.
        const double Peak=Civic?.469:.518;
        const double Fall=Station<Peak ? (Civic?4.64:5.3)*Sq((Peak-Station)/Peak)
            : (Civic?6.91:4.7)*Sq((Station-Peak)/(1.-Peak));
        const double Sweep=BodyBuck::GlassFit[Civic?7:8].Header(Station,U);
        const double Roll=(Civic?3.61:4.31)*Sq(U)+(Civic?2.66:3.08)*Sq(Sq(U));
        return {Q+Sweep,U*(D.Eave+(Civic?2.9:3.7)*FMath::Sin(Station*UE_DOUBLE_PI)),
            D.Height-Fall-Roll};
    }
    FVector Glazing(bool Front,double V,double U) const
    {
        const FVector Base=Skin(Front?D.Cowl:-D.Hatch,U*.889);
        const double T=Front?1.:0.;
        return FMath::Lerp(Base,Roof(T,U),V)+Z*BodyBuck::GlassFit[Civic?7:8].Rise(V,T);
    }
    // New front tool. Measurements and the projection assumptions are in
    // docs/road-fl5-zn8-dies.md. X is forward (axle-midpoint frame), Y runs
    // from the centre to the wing. Z and every return depth are in cm.
    double JoinX() const { return D.Axle+D.FrontR+(Civic?4.24:4.02); }

    void SeatsAndDoors(FMesh* DriverSeat,const FColor& Seat,const FColor& Insert,const FColor& Accent,const FColor& Alc)
{
        // Rear cushion, two folding backs, cargo shelf beneath the hatch.
        const double Rear=Civic?-121.:-100.;
        M.Loft({{Rear-29.,40.7,21.,57.},{Rear-22.,41.5,23.,69.},{Rear-11.,41.6,24.,64.},
            {Rear,41.5,22.,43.},{Rear+19.,Civic?41.6:52.,23.,39.}},Alc,.55,19);
        for(double Side:{-1.,1.})
        {
            M.Loft({{Rear-24.,13.4,66.,87.,Side*35.},{Rear-12.,13.1,66.,84.,Side*35.}},Hide,.66,20);
            const double Y0=Side*37.;
            FMesh& Bottom=(Side>0.&&DriverSeat)?DriverSeat[0]:M;
            FMesh& BackSeat=(Side>0.&&DriverSeat)?DriverSeat[1]:M;
            Bottom.Loft({{-67.,17.,24.,43.01,Y0},{-54.,24.,25.,44.9,Y0},{-23.,22.67,22.,42.9,Y0},
                   {-6.,20.38,23.,40.8,Y0},{-1.8,18.6,26.,37.85,Y0}},Seat,.42,24);
            Bottom.Patch(14,23,[&](int J,int K) {
                const double P=J/13.,R=K/11.-1.;
                return FVector(-56.+49.*P,Y0+14.82*R,40.4+1.52*FMath::Sin(P*UE_DOUBLE_PI)+.83*Sq(R));
            },Insert);
            // Cambered moulded back; the two shoulders are not disconnected rods.
            const auto Back=[&](double H,double U) {
                const double R=FMath::Abs(U);
                const double Z0=38.6+H*(Civic?70.:64.)-(Civic?5.4:3.94)*Sq(Sq(U))*Sq(H);
                const double SeatShape=(20.1-(Civic?9.7:11.4)*Sq(H)+
                    4.8*Bell((H-.715)/.21)-1.84*Bell((H-.29)/.17));
                return FVector(-50.-17.25*H+4.42*Sq(R)+2.19*Bell((R-.85)/.14),Y0+U*SeatShape,Z0);
            };
            BackSeat.Patch(25,25,[&](int J,int K) {
                return Back(J/24.,1.-K/12.);
            },Seat);
            BackSeat.Patch(25,25,[&](int J,int K) {
                const double H=J/24.,U=K/12.-1.;
                return Back(H,U)-X*((7.47+1.2*(1.-Sq(U)))*(1.-.39*Sq(H)));
            },Civic?FColor(51,37,43,129):Hide);
            for(double S:{-1.,1.})
                BackSeat.Patch(24,7,[&](int J,int K) {
                    const double H=J/23.,T=K/6.;
                    return Back(H,S)+S*Y*.64*FMath::Sin(T*UE_DOUBLE_PI*.5)-X*(T*7.47*(1.-.39*Sq(H)));
                },Seat);
            for(double H:{0.,1.})
                BackSeat.Patch(6,25,[&](int J,int K) {
                    const double V=K/12.-1.;
                    return Back(H,V)-X*(J/5.*(7.47+1.2*(1.-Sq(V)))*(1.-.39*Sq(H)));
                },Seat);
            BackSeat.Patch(23,19,[&](int J,int K) {
                return Back(.126+J/22.*.727,1.42*(.5-K/18.))+X*.22;
            },Insert);
            for(double S:{-1.,1.}) for(int J=0;J<18;++J)
            {
                const double H=.13+.716*J/18.;
                BackSeat.Rod(Back(H,S*.753)+X*.35,Back(H+.024,S*.753)+X*.35,.107,Accent,6);
            }
            const auto Door=[&](double Q,double H) {
                return Skin(Q,Side*.875,.214+.776*H)-Side*Y*(1.42+2.48*(1.-H));
            };
            M.Patch(13,44,[&](int J,int K){
                return Door(FMath::Lerp(Civic?-157.:-122.,D.Cowl,K/43.),J/12.);
            },Alc);
            M.Patch(7,41,[&](int J,int K) {
                const double T=K/40.;
                return Door(FMath::Lerp(Civic?-134.:-81.,45.,T),.27+J*.051+.13*T)+
                    FMath::Sin(UE_DOUBLE_PI*T)*(-Side)*Y*(.88+.32*J);
            },Civic?Hide:Accent);
            const FVector Handle=Door(14.,.775);
            M.Loft({{Handle.X-6.5,1.11,Handle.Z-1.12,Handle.Z+1.39,Handle.Y-Side*.38},
                    {Handle.X+5.9,1.37,Handle.Z-.63,Handle.Z+1.39,Handle.Y-Side*.38}},Steel,.48,15);
            const FVector Speaker=Door(38.,.11);
            M.Rod(Speaker-Side*Y*1.42,Speaker,8.6,Hide,22);
            for(int I=-3;I<=3;++I)
            {
                const double Span=7.5-.25*Sq(I);
                M.Line(Speaker-Side*Y*1.59+FVector(-Span,0.,I*1.82),
                       Speaker-Side*Y*1.59+FVector(Span,0.,I*1.82),-Side*Y,.37,Black);
            }
            for(int I=0;I<4;++I)
            {
                const FVector P=Door(6.5+I*2.98,.546);
                M.Oval(P-Side*Y*.82,{1.18,.75,.6},Black,12);
            }
        }
        M.Loft({{-D.Hatch+1.,54.,28.,77.},{Rear-31.,66.,26.,76.},{Rear-25.,64.,26.,68.}},Fabric,.3,24);

}

    void Cabin(FMesh* LegacyLegs=nullptr,FMesh* Pedals=nullptr,FMesh* DriverSeat=nullptr)
    {
        const FColor Alc(33,34,38,223),Vinyl(44,43,47,184),Edge(70,69,72,145);
        const FColor Seat=Civic?FColor(163,21,27,205):FColor(44,44,48,204);
        const FColor Insert=Civic?FColor(142,17,22,234):FColor(68,67,70,215);
        const FColor Accent(Civic?126:141,22,27,148);
        // The wheel tub closes at |Y| = 43. Keep the footwell carpet
        // and the outboard cushion bolsters inboard of the tub; otherwise
        // on the Civic a red strip shows between the tyre and the arch.
        const double TubEnd=-D.Axle+D.RearR+7.;
        M.Loft({{-155.,41.4,14.,23.},{TubEnd,41.8,14.,21.},{-79.,69.,14.,21.},
                {0.,78.,15.,20.},{75.,64.,15.,21.}},Civic?Seat:Fabric,.35,20);
        SeatsAndDoors(DriverSeat,Seat,Insert,Accent,Alc);
        const FColor DashSkin(38,39,42,187), DashLower(31,32,35,211);
        const FColor Inset(17,18,21,204), Satin(90,93,98,153);
        const auto Fascia=[&](double U,double H) {
            const double E=FMath::Abs(U);
            return FVector(22.9+5.17*Sq(E)+7.35*Sq(H-.56)+7.42*Sq(Sq(E)),
                U*(D.Width-10.9),49.83+33.89*H-2.96*Sq(E));
        };
        // GR86 v2's measured shin envelope occupies the original lower
        // driver fascia (180 actual crossings) and upper-dash loft (287).
        // Recess only this positive-Y knee bolster. Its zero-displacement
        // edges retain the centre controls, passenger, instruments, cowl and
        // outer shell. Keep the original vent aperture above Z72 untouched.
        const auto KneeBolster=[&](FVector P) {
            if(DriverSeat && !Civic)
                P.X+=12.*Ease(FMath::Clamp((P.Y-10.)/7.,0.,1.))*
                    Ease(FMath::Clamp((68.-P.Y)/11.,0.,1.))*
                    Ease(FMath::Clamp((72.-P.Z)/4.,0.,1.))*
                    Ease(FMath::Clamp((42.-P.X)/10.,0.,1.));
            return P;
        };
        if(Civic)
            M.Patch(27,63,[&](int J,int K){return Fascia(1.-K/31.,J/26.);},DashSkin);
        else
            M.Patch(27,43,[&](int J,int K){return KneeBolster(Fascia((21.-K)/31.,J/26.));},DashSkin);
        const auto Pad=[&](double T,double U) {
            return FMath::Lerp(Fascia(U,1.),Skin(D.Cowl,U*.889)-Z*.34,T)+
                Z*(1.28*4.*T*(1.-T)-.982*Bell((T-.657)/.19)*Ease((FMath::Abs(U)-.52)/.37));
        };
        M.Patch(18,63,[&](int J,int K){return Pad(J/17.,1.-K/31.);},DashSkin);
        for(double Side:{-1.,1.}) {
            M.Patch(4,27,[&](int J,int K){
                const double U=Side*(.133+.58*K/26.);
                return Pad(.773-.088*Sq(U)+J*.019,U)+Z*.104;
            },Inset);
            for(int K=0;K<18;++K) {
                const double U=Side*(.152+.032*K),T=.773-.088*Sq(U);
                M.Line(Pad(T,U)+Z*.134,Pad(T+.049,U)+Z*.134,Z,.223,Vinyl);
            }
        }
        for(int J=0;J<58;++J) {
            const auto Seam=[&](double T){
                return Fascia(-.158-.549*T,.44+.056*Sq(T))-X*.103;
            };
            M.Line(Seam(J/58.),Seam((J+.697)/58.),-X,.102,Accent);
        }
        if(DriverSeat)
        {
            // A full solid lower-dash loft occupied the actual RHD pedal and
            // shoe space (X38..60, Z18.7..39.2). Keep the upper dash and close
            // the toe board ahead of the original controls instead. This is a
            // visual interior-only v2 footwell; exterior and legacy unchanged.
            if(Civic)
                M.Loft({{25.3,D.Width-11.2,47.1,53.2},{38.,D.Width-12.7,43.,58.4},
                    {60.,D.Width-13.4,45.,65.98}},DashLower,.48,31);
            else
            {
                constexpr int32 Sides=31;
                const FSection Sections[]={{25.3,D.Width-11.2,47.1,53.2},
                    {38.,D.Width-12.7,43.,58.4},{60.,D.Width-13.4,45.,65.98}};
                const auto Ring=[&](int32 J,double A) {
                    const auto& S=Sections[J];
                    return FVector(S.XPos,S.Centre+S.HalfWidth*FMesh::Round(FMath::Cos(A),.48),
                        .5*(S.Top+S.Base+(S.Top-S.Base)*FMesh::Round(FMath::Sin(A),.48)));
                };
                M.Skin(3,Sides,[&](int32 J,double A){return KneeBolster(Ring(J,A));},DashLower,false);
                // Subdivide the broad front cap radially: the original
                // centre fan bridged the recessed leg space even after its
                // outside ring was displaced. The original section outline
                // remains the rim; the local forward recess follows all
                // 16 radial strips. Rear cap at X60 has zero displacement.
                for(int32 End:{0,2})
                {
                    FVector C=FVector::ZeroVector;
                    for(int32 K=0;K<Sides;++K)C+=Ring(End,2.*PI*K/Sides)/double(Sides);
                    const int32 Steps=End==0?16:1;
                    M.Patch(Steps+1,Sides,[&](int32 J,int32 K){
                        const double A=(End==0?2.:-2.)*PI*K/Sides;
                        return KneeBolster(FMath::Lerp(C,Ring(End,A),J/double(Steps)));
                    },DashLower,true);
                }
            }
            // Passenger lower kick panel retains its visual closure. The right
            // driver-side lower area is open to the carpet/forward toe board.
            M.Loft({{38.,(D.Width-12.7)*.48,39.2,47.,-(D.Width-12.7)*.50},
                {60.,(D.Width-13.4)*.48,18.7,50.,-(D.Width-13.4)*.50}},DashLower,.40,24);
            M.Loft({{62.,D.Width-13.4,17.6,48.},{64.,D.Width-13.4,17.6,48.}},DashLower,.22,24);
        }
        else
            M.Loft({{25.3,D.Width-11.2,47.1,53.2},{38.,D.Width-12.7,39.2,58.4},
                {60.,D.Width-13.4,18.7,65.98}},DashLower,.48,31);
        for(double Side:{-1.,1.})
        {
            // Soft cabin return closes the angled opening below the cowl and
            // wraps across the inner windscreen leg without body paint.
            M.Patch(Civic?15:27,26,[&](int J,int K) {
                const double T=K/25., H=J/(Civic?14.:26.);
                const FVector Inside=Fascia(Side,H);
                const FVector Out=Skin(FMath::Lerp(24.,D.Cowl,T),Side*.885,.29+.682*H)-Side*Y*.81;
                return FMath::Lerp(Inside,Out,T)+Side*Y*.8*4.*T*(1.-T);
            },DashSkin);
        }
        M.Loft({{21.4,13.4,72.5,87.,37.},{25.1,14.3,72.,91.46,37.},
            {38.2,15.15,71.92,92.05,37.},{42.8,14.91,73.2,91.01,37.}},DashSkin,.42,30);
        M.Patch(7,24,[&](int J,int K){
            const double T=K/23.-.5;
            return FVector(20.62+.15*Sq(T),37.+T*24.32,76.2+J*1.89);
        },Screen);
        M.Rod({33.,37.,73.1},{6.,37.,74.},4.68,DashLower,14);
        const double Hz=Civic?88.3:76.2, W=Civic?10.87:11.72, H=Civic?5.85:5.52;
        const double ScreenX=Civic?21.89:22.92;
        // Thin shaped bezel with a flat, subdued display surface.
        M.Loft({{ScreenX+.05,W*.986,Hz-H*.99,Hz+H*.99},{ScreenX+.48,W,Hz-H,Hz+H},
                {ScreenX+(Civic?2.37:4.2),W*.975,Hz-H-.11,Hz+H*.957}},Inset,.14,32);
        const auto Quad=[&](double U0,double U1,double H0,double H1,double Depth,FColor Tint) {
            M.Patch(2,2,[&](int J,int K) {
                return FVector(Depth,FMath::Lerp(U1,U0,double(J)),FMath::Lerp(H0,H1,double(K)));
            },Tint);
        };
        Quad(-W*.919,W*.919,Hz-H*.888,Hz+H*.888,ScreenX-.08,FColor(20,22,27,182));
        if(Civic)
        {
            M.Loft({{24.29,7.98,79.86,84.71},{26.45,7.45,78.86,85.45},
                    {34.04,7.55,79.36,84.55}},DashLower,.39,19);
            // Two rows of individually drawn launcher symbols and
            // compact legends on the recessed panel, not repeated dashes.
            const FColor Tiles[]={ {54,77,97,19},{98,66,59,19},{95,71,67,19},{55,86,69,19},
                 {52,70,87,19},{75,85,96,19},{62,75,93,19},{78,86,62,19} };
            for(int R=0;R<2;++R) for(int C=0;C<4;++C)
            {
                const double U=-7.59+C*3.84, V=Hz+2.06-R*3.72;
                Quad(U-1.75,U+1.75,V-1.63,V+1.58,ScreenX-.132,Tiles[R*4+C]);
                ConsoleArt::Launcher({M,{ScreenX-.185,U,V}},R*4+C,ConsoleArt::Porcelain);
            }
            for(int K=0;K<5;++K)
            {
                const FVector A(ScreenX-.204,-7.06+3.23*K,Hz-4.37);
                M.Line(A-Y*.25,A+Y*.25,-X,.118,Satin);
            }
            for(int K=0;K<3;++K)
            {
                const FVector A(ScreenX-.204,8.21,Hz+3.19-1.62*K);
                M.Line(A-Y*.28,A+Y*.28,-X,.144,Satin);
            }
            M.Rod({ScreenX-.66,8.21,Hz-2.56},{ScreenX-.14,8.21,Hz-2.56},.67,Satin,18);
            const auto Register=[&](double U,double V,double Depth) {return Fascia(U/(D.Width-10.9),V)-X*Depth;};
            M.Patch(8,69,[&](int J,int K){return Register(-65.+130.*K/68.,.626+.156*J/7.,.73);},Inset);
            for(int I=0;I<3;++I) for(int K=0;K<65;++K)
            {
                const double U=-62.8+K*1.93+.65*(I%2), V=.653+.043*I;
                M.Line(Register(U,V,.82),Register(U+.69,V+.018,.82),-X,.137,Satin);
                M.Line(Register(U+.69,V+.018,.82),Register(U+1.33,V,.82),-X,.137,Satin);
            }
            for(double U:{-54.,-17.,49.})
                M.Rod(Register(U-.63,.682,1.02),Register(U+.73,.718,1.12),.385,DashLower,13,.68);
            M.Patch(3,69,[&](int J,int K){return Register(-64.+128.*K/68.,.617+.008*J,.81);},Satin);
        }
        else
        {
            // The launch Japanese press car has a blank, optional head unit.
            Quad(-9.22,9.22,Hz-3.92,Hz+3.92,ScreenX-.128,FColor(25,31,36,133));
            const ConsoleArt::FPanel Page{M,{ScreenX-.207,0.,Hz}};
            Page.Mark("TRACK",-5.85,1.79,.968,ConsoleArt::Porcelain);
            Page.Line(-8.21,.562,-3.44,.562,.137,ConsoleArt::Coral);
            Page.Mark("AOYAMA",-5.85,-.79,.773,ConsoleArt::Fog);
            ConsoleArt::Circuit({M,Page.At(2.69,-.04),5.29},FColor(200,211,214,19),false);
            for(double Side:{-1.,1.}) for(int K=0;K<3;++K)
            {
                const double P=Hz+1.87-1.76*K;
                M.Line({ScreenX-.153,Side*10.09,P},{ScreenX-.153,Side*10.42,P},-X,.125,Satin);
            }
            for(double Side:{-1.,1.})
            {
                // The GR86 dash ends in a real through opening. The outer
                // perimeter follows the existing dash grid; its inner edge
                // is the shoulder of the round vent, not an overlapping cap.
                constexpr int32 Vertical=26, Across=10, Segments=2*(Vertical+Across);
                const double UMin=Side<0.?-1.:21./31., UMax=Side<0.?-21./31.:1.;
                const double UCenter=Side*.827, HCenter=.801, Half=D.Width-10.9;
                const FVector A=Fascia(UCenter,HCenter)-X*.68;
                const auto Border=[&](int32 K) {
                    if(K<Vertical) return FVector2D(UMin,K/double(Vertical));
                    K-=Vertical;
                    if(K<Across) return FVector2D(FMath::Lerp(UMin,UMax,K/double(Across)),1.);
                    K-=Across;
                    if(K<Vertical) return FVector2D(UMax,1.-K/double(Vertical));
                    return FVector2D(FMath::Lerp(UMax,UMin,(K-Vertical)/double(Across)),0.);
                };
                const auto Turn=[&](int32 K) {
                    const FVector2D B=Border(K);
                    return FVector((B.X-UCenter)*Half,(B.Y-HCenter)*33.89,0.).GetSafeNormal();
                };
                const auto Rim=[&](int32 K,double Radius,double Depth) {
                    const FVector T=Turn(K)*Radius;
                    return A+FVector(Depth-Side*.129*T.X+.075*T.Y,T.X,T.Y);
                };
                M.Patch(24,Segments,[&](int J,int K) {
                    constexpr int32 Shoulder=18;
                    if(J>Shoulder)
                    {
                        const double R[]={5.80,5.45,5.09,4.72,4.45,4.26};
                        const double D[]={.0,.08,-.11,-.43,-.48,-.41};
                        return Rim(K,R[J-Shoulder],D[J-Shoulder]);
                    }
                    const FVector2D B=Border(K);
                    const FVector T=Turn(K)*5.8;
                    const double U=UCenter+T.X/Half;
                    const double H=(A.Z+T.Y-49.83+2.96*Sq(U))/33.89;
                    const double F=J/double(Shoulder);
                    return KneeBolster(Fascia(FMath::Lerp(B.X,U,F),FMath::Lerp(B.Y,H,F))
                        + X*(Ease(F)*(Rim(K,5.8,0.).X-Fascia(U,H).X)));
                },DashSkin,true);
                const FColor Bead(62,65,69,172), Vane(49,51,55,190);
                M.Patch(4,Segments,[&](int J,int K) {
                    const double R[]={4.26,4.18,4.06,3.93};
                    const double D[]={-.41,-.48,-.43,-.31};
                    return Rim(K,R[J],D[J]);
                },Bead,true);
                M.Patch(4,Segments,[&](int J,int K) {
                    const double R[]={3.93,3.79,3.68,.04};
                    const double D[]={-.31,.74,2.5,2.7};
                    return Rim(K,R[J],D[J]);
                },Inset,true);
                M.Rod(A+X*2.69,A+X*2.75,.30,Inset,12);
                for(int K=0;K<5;++K)
                {
                    // Fine radial vanes and the circular direction knob,
                    // recessed just behind the rim like the launch RZ.
                    const double T=UE_DOUBLE_PI*(.5+K*.4);
                    const FVector R=Y*FMath::Cos(T)+Z*FMath::Sin(T);
                    const double Tilt=-Side*.129*R.Y+.075*R.Z;
                    M.Rod(A+R*.55+X*(.35+Tilt*.55),A+R*3.76+X*(.61+Tilt*3.76),.153,Vane,10,1.8);
                }
                M.Patch(3,48,[&](int J,int K) {
                    const double T=K*(-UE_DOUBLE_PI/24.), R=2.77-.061*J;
                    const double U=R*FMath::Cos(T), H=R*FMath::Sin(T);
                    return A+FVector(.88+.075*J-Side*.129*U+.075*H,U,H);
                },DashLower,true);
                M.Rod(A+X*.11,A+X*.57,.88,DashLower,22);
                M.Rod(A+X*.03,A+X*.25,.577,Bead,22);
                const double U=Side*6.28;
                M.Loft({{22.85,5.45,82.62,86.43,U},{23.41,5.72,82.34,86.53,U},
                        {26.18,5.54,82.43,86.31,U}},Inset,.36,20);
                for(int J=0;J<3;++J)
                    M.Line({22.74,U-4.78,83.28+.89*J},{22.74,U+4.78,83.28+.89*J},-X,.135,DashLower);
            }
            M.Patch(4,37,[&](int J,int K) {
                return Fascia(FMath::Lerp(-.763,-.212,K/36.),.651+.014*J)-X*(.19+.07*J);
            },Satin);
        }
        M.Loft({{21.38,13.42,56.62,68.35},{25.4,13.89,56.31,68.54},
                {31.36,13.32,55.36,68.7}},DashLower,.43,26);
        for(double U:{-8.3,0.,8.3})
        {
            const FVector A(21.18,U,Civic?62.69:63.78);
            M.Rod(A-X*.08,A+X*.61,2.68,Satin,24);
            M.Rod(A-X*.27,A+X*.12,2.32,Inset,24);
            ConsoleArt::Rotary(M,A-X*.335,2.32,U==0.?0:U<0.?-1:1,!Civic);
        }
        for(int K=0;K<8;++K){
            const double U=-9.38+2.68*K;
            M.Loft({{21.12,.72,57.51,58.61,U},{22.11,.86,57.4,58.76,U}},Inset,.32,10);
            M.Line({21.06,U-.3,58.04},{21.06,U+.3,58.04},-X,.096,Satin);
        }
        // The forward tunnel used to run straight through the controls,
        // burying the lower halves of all three rotaries and the key bank.
        M.Loft({{-89.,10.,17.,45.5},{-42.,11.7,17.,45.1},{0.,12.7,17.,50.3},
                 {16.,13.4,16.,52.6},{22.,13.8,16.,55.41},{38.,15.1,16.,68.7}},Alc,.34,22);
        M.Loft({{12.5,9.49,49.3,53.61},{18.,10.19,49.5,53.54},{22.5,10.81,49.8,55.76}},Inset,.30,24);
        for(double U:{-9.1,9.1})
            M.Rod({-44.,U,45.1},{10.,U*1.19,54.34},.61,Edge,10);
        M.Loft({{-2.8,6.27,47.8,52.12},{3.98,6.72,47.9,54.45},{13.,5.39,49.64,55.58}},Black,.24,22);
        ConsoleArt::SelectorBoot(M,{4.19,0.,53.12},{3.34,0.,60.04},5.55,Accent);
        if(!Civic) M.Rod({-24.,8.21,46.8},{-5.1,8.39,50.38},2.17,Hide,20,.82);
        for(double Q:{-36.,-24.})
        {
            M.Rod({Q,0.,44.8},{Q,0.,46.28},4.68,Hide,22);
            M.Rod({Q,0.,46.25},{Q,0.,46.42},3.98,Black,22);
        }
        // Optional v2 components use the physical RHD pedal order.
        // The null path retains the original geometry (including its pedal shape).
        int32 PedalIndex=0;
        for(double U:{25.7,36.8,47.7})
        {
            FMesh& Pedal=Pedals?Pedals[PedalIndex]:M;
            const bool Throttle=Pedals?PedalIndex==2:U<30.;
            const double PedalZ=Throttle?25.1:29.36;
            Pedal.Rod({59.,U,PedalZ-3.},{56.2,U,PedalZ+5.},.82,Hide,10);
            Pedal.Oval({55.8,U,PedalZ},{.81,2.79,Throttle?5.76:3.38},Steel,20);
            for(int I=-2;I<=2;++I)
                Pedal.Line({55.1,U-2.02,PedalZ+I*1.14},{55.1,U+2.02,PedalZ+I*1.14},-X,.26,Hide);
            ++PedalIndex;
        }
        const FVector S0=Roof(.877,0.);
        M.Rod(S0-Z*.57,S0+FVector(6.26,0.,-9.5),1.17,Black,10);
        const FVector A=S0+FVector(6.41,0.,-9.71);
        M.Loft({{A.X-1.86,11.6,A.Z-3.16,A.Z+3.14},{A.X+1.66,11.92,A.Z-3.21,A.Z+3.36}},
            Black,.40,22);
        M.Loft({{A.X-1.94,10.86,A.Z-2.67,A.Z+2.58},{A.X-1.66,10.8,A.Z-2.67,A.Z+2.58}},
            FColor(80,105,119,124),.38,22);
        FMesh& Legs=LegacyLegs?*LegacyLegs:M;
        for(double Side:{-1.,1.})
        {
            Legs.Rod({-39.,37.+Side*8.,44.},{5.,37.+Side*10.,53.},7.8,Fabric,13);
            Legs.Rod({5.,37.+Side*10.,53.},{46.,37.+Side*9.,24.},6.2,Fabric,12);
            Legs.Oval({48.,37.+Side*9.,24.},{10.,5.,5.},Black,14);
        }
    }

    int32 Build(FMesh* LegacyLegs=nullptr,FMesh* Pedals=nullptr,FMesh* DriverSeat=nullptr)
    {
        FSculptedShell Form;
        const FSculptBody& Body=Civic?RoadSculptData::Civic:RoadSculptData::Gr86;
        if(!Form.Unpack(Body,Paint,M,Glass,Stop,Optics)) return INDEX_NONE;
        PlatePos=Body.Plate;
        CabinMirror(M,Glazing(true,.952,0.)-Z*2.4,Civic?7:8);
        const int32 CabinStart=M.P.Num();
        const int32 LegStart=LegacyLegs?LegacyLegs->P.Num():0;
        const int32 PedalStart[3]={Pedals?Pedals[0].P.Num():0,Pedals?Pedals[1].P.Num():0,Pedals?Pedals[2].P.Num():0};
        const int32 SeatStart[2]={DriverSeat?DriverSeat[0].P.Num():0,DriverSeat?DriverSeat[1].P.Num():0};
        Cabin(LegacyLegs,Pedals,DriverSeat);
        Form.Tuck(M,CabinStart,Civic?17.6:0.);
        if(LegacyLegs) Form.Tuck(*LegacyLegs,LegStart,Civic?17.6:0.);
        if(Pedals) for(int32 K=0;K<3;++K) Form.Tuck(Pedals[K],PedalStart[K],Civic?17.6:0.);
        if(DriverSeat) for(int32 K=0;K<2;++K) Form.Tuck(DriverSeat[K],SeatStart[K],Civic?17.6:0.);
        return CabinStart;
    }
};

FMesh CivicGr86Steering(bool Civic)
{
    FMesh M;
    const FColor Edge(70,69,72,145);
    M.Skin(57,13,[&](int J,double A){
        const double T=J*UE_DOUBLE_PI/28.;
        const double R=16.92+(Civic?1.47:1.56)*FMath::Cos(A)+.38*Sq(FMath::Cos(T));
        const double V=R*FMath::Sin(T);
        return FVector(1.48*FMath::Sin(A),R*FMath::Cos(T),Civic?FMath::Max(-16.36,V):V);
    },Civic?Fabric:Hide,false);
    M.Loft({{-4.28,4.54,-4.12,4.80},{-3.72,6.45,-5.70,5.08},{-.33,6.47,-6.05,6.04},
        {2.86,5.61,-5.52,5.52}},Black,.4,24);
    // Horn cushion insert. Match the radius of the moulded airbag,
    // rather than floating a flat medallion over its return.
    M.Patch(4,32,[&](int J,int K) {
        const double A=UE_DOUBLE_PI*K/16.,R=2.15+J*.113;
        return FVector(-4.48+.084*J,R*FMesh::Round(FMath::Cos(A),Civic?.498:1.),
            .31+.916*R*FMesh::Round(FMath::Sin(A),Civic?.498:1.));
    },Steel,true);
    M.Loft({{-4.443,2.137,-1.70,2.31},{-4.26,2.27,-1.77,2.39}},
        Civic?Ruby:Hide,Civic?.47:1.,24);
    for(double S:{-1.,1.})
    {
        M.Line({-4.475,.08*S,-.72},{-4.47,1.22*S,1.13},-X,.292,Steel);
        M.Line({-4.475,.62*S,1.09},{-4.47,1.29*S,1.09},-X,.28,Steel);
        const FColor Spoke=Civic?Black:Steel;
        M.Rod({.36,5.51*S,-.93},{.10,15.85*S,1.2},2.47,Spoke,16,.81);
        M.Rod({-.48,3.27*S,-4.27},{.32,5.35*S,-15.43},1.45,Spoke,11);
        M.Loft({{-3.25,3.32,-1.47,1.54,9.52*S},{-2.96,3.55,-1.68,1.77,9.52*S},
            {-.72,3.71,-1.77,1.95,9.52*S}},Hide,.46,12);
        M.Rod({-2.84,6.1*S,-1.28},{-2.86,13.6*S,-.58},.7,Hide,12);
        M.Line({-3.326,6.32*S,-1.2},{-3.326,12.52*S,-1.16},-X,.245,Steel);
        for(int J=0;J<4;++J) {
            const double C=(6.9+J*1.65)*S;
            M.Loft({{-3.53,.508,.058,.98,C},{-3.46,.64,-.084,1.1,C},
                {-1.29,.69,-.102,1.11,C}},Edge,.49,10);
            M.Line({-3.57,C-.212,.49},{-3.57,C+.212,.49},-X,.128,Steel);
        }
        for(int J=0;J<22;++J)
        {
            const double A=(J*.093+.36)*S;
            M.Rod({-1.39,16.1*FMath::Cos(A),16.1*FMath::Sin(A)},
                  {-1.39,16.1*FMath::Cos(A+.049*S),16.1*FMath::Sin(A+.049*S)},
                  .104,Ruby,6);
        }
    }
    return M;
}

FMesh CivicGr86Readout(int32 Gear,int32 RPMBand,bool Civic)
{
    FMesh M;
    const auto At=[&](double U,double H){return FVector(20.40,37.+U,(Civic?82.3:81.57)+H);};
    static constexpr int BitsByGear[10]={84,6,91,79,102,109,125,7,127,111};
    const int Bits=BitsByGear[FMath::Clamp(Gear,0,9)];
    const auto Bar=[&](double A,double B,double C,double D,int Bit){
        M.Line(At(A,B),At(C,D),-X,.54,(Bits&Bit)?Pixel:Screen);
    };
    Bar(-1.17,2.6,1.17,2.6,1); Bar(1.17,2.6,1.17,0.,2); Bar(1.17,0.,1.17,-2.6,4);
    Bar(-1.17,-2.6,1.17,-2.6,8); Bar(-1.17,-2.6,-1.17,0.,16); Bar(-1.17,0.,-1.17,2.6,32);
    Bar(-1.17,0.,1.17,0.,64);
    if(Civic)
    {
        for(int J=0;J<18;++J)
        {
            const double U=-10.16+J*1.196;
            const double V=4.27+.28*(1.-Sq(U/11.));
            M.Line(At(U,V),At(U+.83,V+.06),-X,1.04,
                   J>=RPMBand?FColor(31,39,43,70):J>=15?Hot:Pixel);
        }
        for(double S:{-1.,1.})
            for(int J=0;J<5;++J)
                M.Line(At(S*6.1,-1.1-J*.7),At(S*(8.3+.33*J),-1.1-J*.7),-X,.31,Ice);
    }
    else
    {
        for(int J=0;J<33;++J)
        {
            const double A=(-.746+1.492*J/32.)*UE_DOUBLE_PI;
            const double Y0=6.13*FMath::Sin(A),Z0=5.64*FMath::Cos(A);
            M.Line(At(Y0*(J%4?.859:.78),Z0*(J%4?.859:.78)),At(Y0,Z0),-X,
                J%4?.22:.43,J>28?Ruby:Ice);
        }
        const double A=(-.746+1.492*FMath::Clamp(RPMBand,0,18)/18.)*UE_DOUBLE_PI;
        M.Line(At(FMath::Sin(A)*3.2,FMath::Cos(A)*3.18),
               At(FMath::Sin(A)*5.75,FMath::Cos(A)*5.28),-X,.45,Ruby);
    }
    return M;
}
struct FCivicGr86Axle
{
    bool Civic,Front;
    double Side,R,H,B,Disc;
    FVector Axis;
    FCivicGr86Axle(bool bCivic,bool bFront,double Sign)
        :Civic(bCivic),Front(bFront),Side(Sign),R(Civic?32.08:31.46),
         H(Civic?13.25:10.75),B(Civic?24.13:22.86),
         Disc(Civic?(Front?17.5:15.25):(Front?14.7:14.5)),Axis(Sign*Y) {}
    static FVector Radial(double A){return X*FMath::Cos(A)+Z*FMath::Sin(A);}
    void Revolve(FMesh& M,std::initializer_list<FVector2D> Steps,FColor Tint,int Samples=60) const
    {
        M.Patch(int32(Steps.size()),Samples,[&](int J,int K){
            const auto& P=Steps.begin()[J];
            return Axis*P.X+P.Y*Radial(Side*2.*UE_DOUBLE_PI*K/Samples);
        },Tint,true);
    }
    FMesh RollingMesh() const
    {
        FMesh M;
        const FVector2D P[]={{-H+1.2,B+.07},{-H+.15,B+1.72},{-H+.11,R-3.1},{-H+.81,R-1.62},
            {-H+2.15,R-.28},{-H+3.16,R},{-5.21,R},{-4.67,R-.46},{-4.29,R},{-.61,R},{-.41,R-.58},
            {.42,R-.58},{.64,R},{4.44,R},{4.67,R-.42},{5.21,R},{H-3.16,R},{H-2.15,R-.28},
            {H-.81,R-1.62},{H-.11,R-3.1},{H-.15,B+1.72},{H-1.2,B+.07}};
        M.Skin(UE_ARRAY_COUNT(P),64,[&](int J,double A){return Y*P[J].X+P[J].Y*Radial(A);},Rubber,false,true);
        const FColor PaintWheel=Civic?FColor(37,39,42,140):FColor(53,53,58,143);
        Revolve(M,{{-H+1.1,B+.05},{-H+1.4,B-.86},{H-1.86,B-.92},{H-.87,B-.84},
            {H-.64,B-.21},{H-.69,B+.16},{H-1.28,B+.28}},PaintWheel,64);
        Revolve(M,{{H-.58,B-.58},{H-.44,B-.19},{H-.68,B+.10}},FColor(85,88,94,150),64);
        const double X0=H-7.75;
        Revolve(M,{{X0-.55,9.9},{X0-.55,Disc-.19},{X0-.26,Disc},{X0+.48,Disc},
            {X0+.52,Disc-.29},{X0+.52,10.2}},FColor(126,126,132,130),50);
        Revolve(M,{{X0+.53,10.19},{H-5.55,8.72},{H-3.45,6.41}},FColor(67,70,74,123),30);
        M.Ring(Axis*(H-3.1),6.47,.87,PaintWheel,30);
        M.Ring(Axis*(H-2.3),3.27,.39,Black,24);
        for(int K=0;K<5;++K)
            M.Ring(Axis*(H-2.12)+Radial(K*2.*UE_DOUBLE_PI/5.)*4.68,.481,.55,Steel,8);
        for(int S0=0;S0<10;++S0)
        {
            const double A=Civic?S0*UE_DOUBLE_PI/5.:
                (S0/2)*UE_DOUBLE_PI/2.5+((S0&1)?.079:-.079);
            const FVector F=Radial(A),G=Radial(A+UE_DOUBLE_PI*.5);
            const double Phase=Civic?1.:((S0&1)?1.:-1.);
            const auto Point=[&](double T,double U,double V) {
                const double Radius=FMath::Lerp(Civic?5.29:5.06,B-.62,T);
                const double Width=(Civic?1.36:1.31)-.33*Ease(T);
                const double Sweep=Phase*(Civic?.47:.68)*Sq(T)+.53*FMath::Sin(T*UE_DOUBLE_PI);
                return F*Radius+G*(Width*U+Sweep)+Axis*(H-3.16+2.29*Sq(T)+V);
            };
            M.Skin(14,10,[&](int J,double T){return Point(J/13.,
                FMesh::Round(FMath::Cos(T),.49),FMesh::Round(FMath::Sin(T),.38)*.73-.53);
            },PaintWheel);
            M.Patch(3,14,[&](int J,int K){
                return Point(K/13.,J*.49-.49,.204-.075*Sq(J-1));
            },FColor(Civic?48:62,Civic?51:65,Civic?55:67,136));
        }
        return M;
    }
    FMesh BrakeCaliper() const
    {
        FMesh M;
        const double X0=H-7.75,A0=Front?2.83:.29;
        const auto Point=[&](double T,double H0,double Depth){
            return Radial(A0+T*(Civic?.551:.441))*(Disc-4.6+5.62*H0+.85*Sq(T))+Axis*(X0+Depth);
        };
        const FColor Finish=Civic&&Front?FColor(156,31,31,109):FColor(75,77,80,145);
        for(double S:{-1.,1.})
            M.Skin(17,14,[&](int J,double C){
                const double T=J/8.-1.;
                return Point(T,.5+.5*FMesh::Round(FMath::Sin(C),.43),
                    S*(1.37+1.06*FMesh::Round(FMath::Cos(C),.46)*(1.-.21*Sq(T))));
            },Finish);
        M.Patch(7,18,[&](int J,int K) {
            return Point(K/8.5-1.,1.,-1.44+.48*J);
        },Finish);
        for(double T:{-.63,.63})
        {
            const FVector C=Point(T,.48,2.53);
            M.Rod(C-Axis*.26,C+Axis*.49,.51,Black,9);
            M.Rod(C+Axis*.48,C+Axis*.55,.27,Steel,9);
        }
        return M;
    }
};
