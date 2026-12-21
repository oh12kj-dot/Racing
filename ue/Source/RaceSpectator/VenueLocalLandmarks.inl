// Static local landmarks, built once into the existing opaque facility sections.
// Visual references: Fuji Speedway's facility photographs (not a circuit copy).
bool LocalFoundation(const FTrackGeometry& Track,const FVenueScene& Scene,FFixture& F,
    double S,double T,double HalfX,double HalfY,double& Floor)
{
    F=At(Track,S,T);
    // Terrain grade and clearance checked at corners, edges and centre.
    double Low=TNumericLimits<double>::Max(),High=-TNumericLimits<double>::Max();
    for(double X:{-HalfX,0.,HalfX})
        for(double Y:{-HalfY,0.,HalfY})
        {
            const double Z=Grade(Scene,F,X,Y);
            if(!FMath::IsFinite(Z)) return false;
            Low=FMath::Min(Low,Z); High=FMath::Max(High,Z);
        }
    if(High-Low>2.4 || Low < -8. || High>8.) return false;
    F.Origin.Z+=100.*(High+.025);
    Floor=Low-High-.18;
    return true;
}

bool ApproachTerrace(const FTrackGeometry& Track,const FVenueScene& Scene,FBatch* B)
{
    // The continuous left-hand first bend has an exposed outer bank, unlike
    // the covered main stands. This sits beyond the existing right-hand wall.
    FFixture F;
    double Base=0.;
    if(!LocalFoundation(Track,Scene,F,144.,-34.,17.6,4.8,Base)) return false;
    F.Box(B[Pad],-17.6,17.6,-4.8,4.8,Base,.12);
    for(int32 Row=0;Row<6;++Row)
    {
        const double Y=4.25-1.35*Row,H=.46+.515*Row;
        F.Box(B[Concrete],-17.1,17.1,Y-1.35,Y,.12,H);
        for(int32 Bay=-1;Bay<=1;++Bay)
        {
            const double X=11.23*Bay;
            F.Box(B[SeatLight],X-5.13,X+5.13,Y-1.09,Y-.43,H,H+.17);
            F.Box(B[(Row+Bay)%3==0?Blue:SeatBlue],X-5.13,X+5.13,Y-1.10,Y-.94,H+.17,H+.49);
            // Interrupt the long cast riser with a run of individual
            // moulded seat backs and folded ends. Keep the aisle open.
            for(int32 Chair=0;Chair<17;++Chair)
            {
                const double Mid=X+(Chair-8)*.59;
                F.Box(B[(Chair+Row*11+Bay)%7==0 ? SeatLight : SeatBlue],Mid-.26,Mid+.26,
                      Y-1.13,Y-.93,H+.39,H+.56);
            }
        }
        for(double X:{-5.62,5.62})
        {
            F.Box(B[FrameLight],X-.60,X+.60,Y-.68,Y-.085,H+.13,H+.18);
            F.Box(B[Stripe],X-.56,X+.56,Y-.12,Y-.08,H+.181,H+.184);
        }
    }
    for(double X:{-17.0,-12.8,-8.5,-4.25,0.,4.25,8.5,12.8,17.0})
    {
        F.Box(B[FrameLight],X-.035,X+.035,4.37,4.44,.12,1.24);
        F.Box(B[Steel],X-.04,X+.04,-4.56,-4.48,3.04,4.04);
    }
    F.Box(B[FrameLight],-17.01,17.01,4.36,4.45,1.17,1.23);
    F.Box(B[Steel],-17.04,17.04,-4.58,-4.46,3.96,4.04);
    F.Box(B[Orange],-17.15,-14.75,4.30,4.47,.40,.92);
    F.Box(B[Orange],14.75,17.15,4.30,4.47,.40,.92);
    return true;
}

int32 TracksideBoards(const FTrackGeometry& Track,const FVenueScene& Scene,FBatch* B)
{
    // Swept billboard sites on the outside bank. Even the tilted corners
    // are behind the surveyed wall. Keep all supports on grounded plinths.
    struct FSite { double S,T,W,H,Z; int32 Tint; bool Mast; };
    constexpr FSite Sites[]={
        {3950.,-26.85,4.35,2.04,2.,Blue,false},{4009.,-27.2,3.45,1.66,1.81,CanopyInk,false},
        {1145.,-37.,7.2,2.76,3.12,CanopyInk,true},{1520.,-37.,6.2,2.38,3.27,Blue,false},
        {2598.,-37.,6.8,2.52,2.39,CanopyInk,true},{3321.,-37.,5.6,2.32,1.77,ServiceRed,false}
    };
    int32 Built=0;
    for(const auto& Site:Sites)
    {
        FFixture F;
        const double W=Site.W,H=Site.H,Z=Site.Z;
        double Base=0.;
        if(!LocalFoundation(Track,Scene,F,Site.S,Site.T,W+.25,1.7,Base)) continue;
        constexpr double C=.95882, S=.28402;
        const FVector A=F.Along, T=F.Across;
        F.Along=C*A+S*T; F.Across=C*T-S*A;
        for(double X:{-.67*W,.67*W})
        {
            const double Foot=FMath::Min(Base,Grade(Scene,F,X,-.74)-.46);
            F.Box(B[Concrete],X-.24,X+.24,-1.53,.33,Foot,.16);
            F.Box(B[Steel],X-.078,X+.078,-.20,-.036,.14,Z+H*.944);
            Beam(B[Steel],F.Point(X,-1.21,.123),F.Point(X,-.12,Z+.25),4.6);
            Beam(B[RoofMetal],F.Point(X,-.12,Z+.14),F.Point(-X,-.12,Z+H*.88),3.1);
        }
        F.Box(B[Steel],-W,W,-.10,.10,Z,Z+H);
        F.Box(B[Site.Tint],-W+.07,W-.07,.098,.125,Z+.07,Z+H-.07);
        F.Box(B[WhiteClad],-W+.07,W-.07,.124,.134,Z+.10,Z+.203);
        const double Scale=(2.*W-.8)/14.;
        AoyamaGraphic(B,[&](double X,double Y){return F.Point(-X*Scale,.143,Z+H*.55+(Y-.47)*Scale);});
        if(Site.Mast)
        {
            // Small fixed observation mast and a cluster of unlit
            // luminaires. No light actor or draw outside existing batches.
            const double X=.67*W, Y=-.73;
            F.Box(B[FrameLight],X-.124,X+.124,Y-.118,Y+.118,.12,8.81);
            F.Box(B[Steel],X-.54,X+.54,Y-.12,Y+.14,8.14,8.78);
            for(double Offset:{-.29,.29})
            {
                F.Box(B[ServiceAlloy],X+Offset-.23,X+Offset+.23,Y+.115,Y+.38,8.2,8.69);
                F.Box(B[DeepGlass],X+Offset-.19,X+Offset+.19,Y+.36,Y+.41,8.245,8.65);
                F.Box(B[RoofMetal],X+Offset-.24,X+Offset+.24,Y+.21,Y+.54,8.68,8.72);
            }
        }
        ++Built;
    }
    return Built;
}

void MainStandConcourse(const FFixture& F,FBatch* B)
{
    // Pedestrian stair access in the two aisle openings, not in the safety
    // verge. Continuous silver guard rails give the main straight a linear
    // silhouette; the first-bend bleacher has no canopy or façade band.
    for(double X:{-9.55,9.55})
    {
        for(int32 St=0;St<5;++St)
        {
            const double Y=-.69+.24*St,H=.65-.105*St;
            F.Box(B[Concrete],X-.74,X+.74,Y,Y+.24,.10,H);
            F.Box(B[Stripe],X-.68,X+.68,Y+.19,Y+.235,H+.002,H+.008);
        }
        for(double Dx:{-.80,.80})
        {
            const double D=X+Dx;
            F.Box(B[FrameLight],D-.022,D+.022,.48,.53,.12,1.09);
            F.Box(B[FrameLight],D-.022,D+.022,-.70,-.65,.65,1.63);
            Beam(B[FrameLight],F.Point(D,.505,1.08),F.Point(D,-.674,1.62),.025);
        }
    }
    for(double Y:{-3.03,-3.00})
        F.Box(B[FrameLight],-29.97,29.97,Y,Y+.012,6.30,6.345);
}

