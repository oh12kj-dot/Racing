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
            F.Box(B[SeatLight],X-5.13,X+5.13,Y-1.10,Y-.94,H+.17,H+.49);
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

int32 FinalExitBoards(const FTrackGeometry& Track,const FVenueScene& Scene,FBatch* B)
{
    // Paired face sizes and setbacks on the final exit, with no copied logo.
    // On this track the proper site is between wall and existing main stands.
    int32 Built=0;
    for(int32 I=0;I<2;++I)
    {
        FFixture F;
        const double W=I==0?4.35:3.45, H=I==0?2.04:1.66, Z=I==0?2.00:1.81;
        double Base=0.;
        if(!LocalFoundation(Track,Scene,F,I==0?3950.:4009.,I==0?-26.85:-27.2,W+.1,1.6,Base)) continue;
        // Tilt toward the oncoming track, in plan. The support footprint and
        // the panel tip remain outside the baked right-side wall.
        constexpr double C=.95882, S=.28402;
        const FVector A=F.Along, T=F.Across;
        F.Along=C*A+S*T; F.Across=C*T-S*A;
        for(double X:{-.67*W,.67*W})
        {
            F.Box(B[Concrete],X-.24,X+.24,-.38,.38,Base,.16);
            F.Box(B[Steel],X-.07,X+.07,-.06,.08,.14,Z+.42);
            Beam(B[Steel],F.Point(X,-1.21,.18),F.Point(X,.006,Z+.1),.028);
        }
        F.Box(B[Steel],-W,W,-.10,.10,Z,Z+H);
        F.Box(B[Blue],-W+.07,W-.07,.103,.125,Z+.07,Z+H-.07);
        F.Box(B[WhiteClad],-W+.07,W-.07,.126,.132,Z+.10,Z+.24);
        constexpr int32 Chars=6; // First six Wordmark glyphs are AOYAMA.
        const double P=I==0?.157:.122;
        for(int32 Ch=0;Ch<Chars;++Ch)
            for(int32 Row=0;Row<7;++Row)
                for(int32 Col=0;Col<5;)
                {
                    if(!(Wordmark[Ch][Row]&(16u>>Col))) { ++Col; continue; }
                    const double X1=((Chars*6-1)*.5-Ch*6-Col)*P;
                    do { ++Col; } while(Col<5 && (Wordmark[Ch][Row]&(16u>>Col)));
                    const double X0=((Chars*6-1)*.5-Ch*6-Col)*P;
                    const double Z0=Z+H*.55+(2.5-Row)*P;
                    B[Stripe].Quad(F.Point(X1,.135,Z0),F.Point(X0,.135,Z0),
                                   F.Point(X0,.135,Z0+P),F.Point(X1,.135,Z0+P));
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


bool MidSectorScreen(const FTrackGeometry& Track,FVenueScene& Scene,FBatch* B)
{
    // A free-standing board with a fictional, static race graphic.
    FFixture F; double Base=0.;
    if(!LocalFoundation(Track,Scene,F,2100.,-46.,5.4,2.0,Base)) return false;
    for(double X:{-3.8,3.8})
    {
        F.Box(B[Concrete],X-.45,X+.45,-.65,.65,Base,.18);
        F.Box(B[Steel],X-.13,X+.13,-.12,.12,.15,6.1);
    }
    F.Box(B[Steel],-5.2,5.2,-.18,.18,4.0,9.8);
    F.Box(B[Blue],-5.0,5.0,.181,.20,4.2,9.6);
    // Header, timing tower and stylised circuit graphic make the face readable
    // as an event display without copying a real venue or broadcaster.
    F.Box(B[Steel],-4.85,4.85,.201,.215,8.65,9.43);
    F.Box(B[Orange],-4.68,-3.65,.216,.23,8.82,9.25);
    F.Box(B[Stripe],-3.38,1.5,.216,.23,9.03,9.14);
    F.Box(B[Stripe],2.9,4.62,.216,.23,8.94,9.20);
    F.Box(B[Steel],-4.85,-1.95,.201,.215,4.48,8.48);
    for(int32 Row=0;Row<4;++Row)
    {
        const double Z=7.85-.82*Row;
        F.Box(B[Orange],-4.65,-4.24,.216,.23,Z,Z+.34);
        F.Box(B[Stripe],-4.05,-2.22,.216,.23,Z+.12,Z+.22);
    }
    F.Box(B[Stripe],-1.55,3.92,.216,.23,5.15,5.25);
    F.Box(B[Stripe],3.82,3.92,.216,.23,5.15,7.48);
    F.Box(B[Stripe],.05,3.92,.216,.23,7.38,7.48);
    F.Box(B[Stripe],.05,.15,.216,.23,7.38,8.05);
    F.Box(B[Orange],2.8,3.18,.231,.245,7.27,7.59);
    F.Box(B[Stripe],-4.8,4.8,.216,.23,4.28,4.35);
    // Frame braces and a shallow canopy give the display visible depth.
    F.Box(B[Steel],-5.35,5.35,-.42,.36,9.78,9.96);
    for(double X:{-4.95,4.95})
        F.Box(B[FrameLight],X-.045,X+.045,.205,.24,4.1,9.65);
    Scene.AddSightBarrier(F.Point(-5.35,0.,9.96),F.Point(5.35,0.,9.96));
    return true;
}
