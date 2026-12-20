// Pedestrian access across an infield service lane; visual geometry only.
bool MidSectorServiceBridge(const FTrackGeometry& Track,FVenueScene& Scene,FBatch* B)
{
    constexpr double S=2450., T=-46.;
    FFixture F; double Base=0.;
    if (!LocalFoundation(Track,Scene,F,S,T,16.,10.,Base)) return false;
    // Keep the entire footprint clear of other parts of the circuit.
    for (double X : {-16.,0.,16.})
        for (double Y : {-10.,0.,10.})
            if (!TrackClearOfOtherRoad(Track,S,F.Point(X,Y,0.),2400.)) return false;

    // A compact service lane lies below the walkway, well beyond the track wall.
    F.Box(B[ServiceRoad],-3.6,3.6,-10.,10.,Base,.035);
    F.Box(B[Concrete],-15.8,15.8,-2.3,2.3,Base,.09);
    // Open bridge deck leaves 3.1 m clear over the service lane.
    F.Box(B[Steel],-6.4,6.4,-1.65,1.65,3.10,3.34);
    F.Box(B[Concrete],-6.3,6.3,-1.55,1.55,3.34,3.43);
    for (double X : {-6.1,6.1})
        for (double Y : {-1.45,1.45})
        {
            F.Box(B[Concrete],X-.30,X+.30,Y-.30,Y+.30,Base,.16);
            F.Box(B[Steel],X-.12,X+.12,Y-.12,Y+.12,.12,3.32);
        }
    // Two stairs meet the ends of the deck; steps descend toward the landings.
    for (double Side : {-1.,1.})
    {
        for (int32 I=0;I<12;++I)
        {
            const double A=6.3+I*.68, H=3.34-(I+1)*(3.34/12.);
            const double X0=Side>0 ? A : -A-.68, X1=Side>0 ? A+.68 : -A;
            F.Box(B[Concrete],X0,X1,-1.40,1.40,Base,H);
            F.Box(B[Stripe],X0,X1,-1.40,1.40,H,H+.025);
        }
        for (double Y : {-1.54,1.54})
        {
            for (int32 I=0;I<=4;++I)
            {
                const double X=Side*(6.4+I*2.0), H=3.34-I*(3.34/4.);
                F.Box(B[FrameLight],X-.035,X+.035,Y-.035,Y+.035,H,H+1.10);
            }
            Beam(B[FrameLight],F.Point(Side*6.4,Y,4.44),F.Point(Side*14.4,Y,1.10),.035);
        }
    }
    for (double Y : {-1.54,1.54})
    {
        for (double X : {-6.,-3.,0.,3.,6.})
            F.Box(B[FrameLight],X-.04,X+.04,Y-.04,Y+.04,3.43,4.52);
        F.Box(B[FrameLight],-6.1,6.1,Y-.035,Y+.035,4.45,4.52);
        F.Box(B[Blue],-6.1,6.1,Y-.045,Y+.045,3.50,3.78);
    }
    // Register both faces so the director can account for the new structure.
    Scene.AddSightBarrier(F.Point(-6.4,-1.65,4.52),F.Point(6.4,-1.65,4.52));
    Scene.AddSightBarrier(F.Point(-6.4,1.65,4.52),F.Point(6.4,1.65,4.52));
    return true;
}
