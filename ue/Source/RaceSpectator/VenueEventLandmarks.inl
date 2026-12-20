// Visual-only event buildings. Include after VenueTracksideProps.inl so the
// existing terrain and other-road checks are available.
int32 BuildEventLandmarks(const FTrackGeometry& Track, FVenueScene& Scene, FBatch* B)
{
    int32 Built=0;
    for (double S : {1750.,2700.})
    {
        FFixture F; double Base=0.;
        if (!LocalFoundation(Track,Scene,F,S,-42.,7.,4.,Base)) continue;
        bool Clear=true;
        // Check the whole footprint, including the staircase, against other
        // track sections. Keep a margin beyond the local running surface.
        for (double X : {-7.,0.,7.})
            for (double Y : {-4.,0.,4.})
                if (!TrackClearOfOtherRoad(Track,S,F.Point(X,Y,0.),2400.)) Clear=false;
        for (double D : {-10.,0.,10.})
            if (Track.At(S+D).WidthRight+3. >= 38.) Clear=false;
        // Conservative projected segment boxes: reject walls crossing or
        // touching the footprint, including walls from adjacent track sections.
        for (const FVenueWall& Wall : Track.VenueWalls)
            for (int32 I=1; I<Wall.Points.Num(); ++I)
            {
                const FVector3d& A=Wall.Points[I-1].Bottom;
                const FVector3d& C=Wall.Points[I].Bottom;
                const FVector P(A.X*100.,A.Z*100.,F.Origin.Z), Q(C.X*100.,C.Z*100.,F.Origin.Z);
                const FVector U=(P-F.Origin)/100., V=(Q-F.Origin)/100.;
                const double X0=FVector::DotProduct(U,F.Along), X1=FVector::DotProduct(V,F.Along);
                const double Y0=FVector::DotProduct(U,F.Across), Y1=FVector::DotProduct(V,F.Across);
                if (FMath::Min(X0,X1)<=7.5 && FMath::Max(X0,X1)>=-7.5 &&
                    FMath::Min(Y0,Y1)<=4.5 && FMath::Max(Y0,Y1)>=-4.5) Clear=false;
            }
        if (!Clear) continue;
        F.Box(B[Concrete],-7.,7.,-4.,4.,Base,.18);
        // Enclosed race operations room, elevated viewing deck and roof.
        F.Box(B[WhiteClad],-5.8,3.9,-3.1,3.1,.18,3.3);
        F.Box(B[Concrete],-6.2,4.3,-3.5,3.5,3.25,3.55);
        F.Box(B[WhiteClad],-5.8,3.9,-3.1,3.1,3.55,7.2);
        F.Box(B[RoofMetal],-6.2,4.3,-3.5,3.5,7.2,7.45);
        for (double Z : {1.2,4.6})
        {
            F.Box(B[DeepGlass],-5.3,3.4,3.105,3.14,Z,Z+1.45);
            for (double X : {-3.0,-.5,2.0})
                F.Box(B[FrameLight],X-.035,X+.035,3.14,3.17,Z,Z+1.45);
        }
        // External stair and handrails fit within the tested foundation.
        for (int32 I=0; I<14; ++I)
        {
            const double Y=3.0-I*.42, H=.18+(I+1)*.24;
            F.Box(B[Concrete],4.65,6.65,Y-.42,Y,.18,H);
        }
        for (double X : {4.6,6.7})
            Beam(B[FrameLight],F.Point(X,3.,1.25),F.Point(X,-2.88,4.61),.035);
        for (double X : {-6.0,-3.5,-1.,1.5,4.1})
            F.Box(B[FrameLight],X-.035,X+.035,3.35,3.42,3.55,4.55);
        F.Box(B[FrameLight],-6.05,4.15,3.34,3.43,4.48,4.55);
        F.Box(B[Steel],-5.9,-5.82,-2.9,-2.82,7.4,8.9);
        F.Box(B[Orange],-5.82,-4.65,-2.9,-2.84,8.25,8.85);
        Scene.AddSightBarrier(F.Point(-6.2,3.5,7.45),F.Point(4.3,3.5,7.45));
        Scene.AddSightBarrier(F.Point(-6.2,-3.5,7.45),F.Point(4.3,-3.5,7.45));
        ++Built;
    }
    return Built;
}
