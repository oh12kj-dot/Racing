// Marshal flag posts behind the barrier, included in VenueFacilities.cpp's anonymous namespace.
// Presentation only: a small booth, a flag-light mast, a post number board and a guard rail on a
// foundation that follows the visual terrain. Nothing here is a collider; the booth roof, the
// number board and the light panel are registered as camera sight barriers like the other facilities.

struct FPostSite { bool bOk=false; FFixture F; double Min=0.0, Max=0.0, Upstream=-1.0; };

// The wall that carries the barrier at this station, never a pit wall. Stay 8 m clear of its ends.
const FVenueWall* PostWall(const FTrackGeometry& Track,bool bLeft,double S)
{
    for (const FVenueWall& Wall : Track.VenueWalls)
        if (Wall.bLeft==bLeft && Wall.Points.Num()>1 && !Wall.Id.StartsWith(TEXT("pit_"))
            && S>=Wall.Points[0].S+8.0 && S<=Wall.Points.Last().S-8.0) { return &Wall; }
    return nullptr;
}

bool WallAnchor(const FVenueWall& Wall,double S,FVector& Bottom,FVector& In)
{
    int32 Lo=0, Hi=Wall.Points.Num()-1;
    while (Hi-Lo>1)
    {
        const int32 M=(Lo+Hi)/2;
        if (Wall.Points[M].S<=S) { Lo=M; } else { Hi=M; }
    }
    const FVenueWallPoint& A=Wall.Points[Lo];
    const FVenueWallPoint& B=Wall.Points[Hi];
    if (B.S<=A.S) { return false; }
    const double U=FMath::Clamp((S-A.S)/(B.S-A.S),0.0,1.0);
    const FVector3d Pos=FMath::Lerp(A.Bottom,B.Bottom,U), Dir=FMath::Lerp(A.Inward,B.Inward,U);
    Bottom=FVector(Pos.X,Pos.Z,Pos.Y)*100.0;
    In=FVector(Dir.X,Dir.Z,Dir.Y).GetSafeNormal2D();
    return !In.IsNearlyZero();
}

// Fixture axes: +Y runs from the booth toward the track, +X along the wall in the direction of travel.
FPostSite LocatePost(const FTrackGeometry& Track,FVenueScene& Scene,const VenueTrackside::FFlagPost& Post)
{
    FPostSite Site;
    const FVenueWall* Wall=PostWall(Track,Post.bLeft,Post.S);
    FVector Bottom, In;
    if (!Wall || !WallAnchor(*Wall,Post.S,Bottom,In)) { return Site; }
    constexpr double Behind=3.6, HalfX=3.3, Back=-1.8, Front=2.4;
    const FVector Across=In;
    // +X is the reader's right when looking from the track at the booth, so the number board reads
    // correctly; Upstream says which way along X the oncoming traffic comes from.
    const FVector Along=FVector::CrossProduct(In,FVector::UpVector).GetSafeNormal2D();
    const FVector Travel=(Track.ToUe(Post.S+1.0,0.0)-Track.ToUe(Post.S-1.0,0.0)).GetSafeNormal2D();
    FFixture F{Bottom-In*(Behind*100.0),Along,Across};
    // Every corner of the foundation must stay clear of the road elsewhere on the lap (the hairpin
    // island is narrow) and of the ground: refuse a bad site rather than float a building.
    double Min=TNumericLimits<double>::Max(), Max=-TNumericLimits<double>::Max();
    for (const double X : {-HalfX,0.0,HalfX})
        for (const double Y : {Back,0.0,Front})
        {
            const FVector P=F.Point(X,Y,0.0);
            const double Z=Grade(Scene,F,X,Y);
            if (!FMath::IsFinite(Z)) { return Site; }
            Min=FMath::Min(Min,Z); Max=FMath::Max(Max,Z);
            for (const FTrackStation& St : Track.Stations)
            {
                if (FMath::Abs(Track.Delta(St.S,Post.S))<80.0) { continue; }
                const FVector C(St.Pos.X*100.0,St.Pos.Z*100.0,0.0);
                if (FVector::Dist2D(C,P)<2500.0) { return Site; }
            }
        }
    if (Max-Min>1.6 || Min<-6.0 || Max>6.0) { return Site; }
    F.Origin.Z+=100.0*(Max+0.04);
    Site.bOk=true; Site.F=F; Site.Min=Min; Site.Max=Max;
    Site.Upstream=FVector::DotProduct(Along,Travel)>0.0 ? -1.0 : 1.0;
    return Site;
}

void BuildFlagPost(FFixture& F,double Min,double Max,double Upstream,int32 Number,int32 Index,FBatch* Batch,FVenueScene& Scene)
{
    const int32 Accent=Index%2==0 ? Orange : Blue;
    // Foundation plinth reaching down to the lowest ground under the footprint, then the pad.
    F.Box(Batch[Pad],-3.3,3.3,-1.8,2.4,Min-Max-0.20,0.04);
    F.Box(Batch[Concrete],-1.55,1.55,-1.12,1.12,0.04,0.30);
    // Booth: plastered shell, accent band, glazed track-side window with a counter shelf, flat roof.
    F.Box(Batch[Cream],-1.40,1.40,-1.00,1.00,0.30,2.12);
    F.Box(Batch[Accent],-1.43,1.43,-1.03,1.03,1.92,2.14);
    F.Box(Batch[Glass],-1.05,1.05,0.995,1.03,1.02,1.72);
    F.Box(Batch[Steel],-1.12,1.12,1.00,1.10,0.96,1.02);
    F.Box(Batch[Steel],-1.12,-1.07,1.00,1.03,1.02,1.72);
    F.Box(Batch[Steel],1.07,1.12,1.00,1.03,1.02,1.72);
    F.Box(Batch[Shutter],-1.43,-1.38,-0.60,0.30,0.30,1.78);
    F.Box(Batch[Steel],-1.65,1.65,-1.25,1.40,2.14,2.27);
    // Post number: blue board on the roof front with white seven-segment digits.
    F.Box(Batch[Blue],-0.62,0.62,1.28,1.34,2.27,2.80);
    VenueDigits(Number,2,0.34,[&](double X0,double X1,double Z0,double Z1)
    {
        F.Box(Batch[Stripe],X0,X1,1.34,1.356,2.535+Z0,2.535+Z1);
    });
    // Flag-light mast upstream of the booth: amber, blue and white lenses facing oncoming traffic.
    const auto Span=[&](double A,double B){ return Upstream*A<Upstream*B ? TPair<double,double>(A,B) : TPair<double,double>(B,A); };
    const auto Pole=Span(2.10,2.18), Panel=Span(1.66,2.62);
    F.Box(Batch[Steel],Pole.Key,Pole.Value,-0.04,0.04,0.04,3.40);
    F.Box(Batch[Steel],Panel.Key,Panel.Value,0.04,0.17,2.55,3.45);
    const int32 Lenses[3]={Orange,Blue,WhiteClad};
    for (int32 I=0; I<3; ++I)
    {
        const double X=Upstream*(2.14+0.26*(I-1)+0.0)+0.0;
        F.Box(Batch[Lenses[I]],X-0.10,X+0.10,0.17,0.20,2.84,3.16);
    }
    // Guard rail across the front: two stamped W-beam bands on slim posts, rail height 0.74 m.
    for (const double X : {-2.9,-1.45,0.0,1.45,2.9})
        F.Box(Batch[Steel],X-0.045,X+0.045,1.80,1.90,0.04,0.92);
    F.Box(Batch[RoofMetal],-3.0,3.0,1.74,1.80,0.50,0.76);
    F.Box(Batch[Steel],-3.0,3.0,1.70,1.74,0.56,0.62);
    F.Box(Batch[Steel],-3.0,3.0,1.70,1.74,0.66,0.72);
    // Camera sight: the three opaque parts that stand above the 1.1 m barrier.
    Scene.AddSightBarrier(F.Point(-1.65,1.40,2.27),F.Point(1.65,1.40,2.27));
    Scene.AddSightBarrier(F.Point(-0.62,1.34,2.80),F.Point(0.62,1.34,2.80));
    Scene.AddSightBarrier(F.Point(Upstream*1.66,0.17,3.45),F.Point(Upstream*2.62,0.17,3.45));
}

int32 BuildFlagPosts(const FTrackGeometry& Track,FVenueScene& Scene,FBatch* Batch)
{
    int32 Built=0, Skipped=0;
    FString Report;
    for (int32 Index=0; Index<UE_ARRAY_COUNT(VenueTrackside::FlagPosts); ++Index)
    {
        const VenueTrackside::FFlagPost& Post=VenueTrackside::FlagPosts[Index];
        FPostSite Site=LocatePost(Track,Scene,Post);
        Report+=FString::Printf(TEXT("post=%d s=%.0f side=%s %s\n"),Index+1,Post.S,Post.bLeft ? TEXT("left") : TEXT("right"),
            Site.bOk ? TEXT("built") : TEXT("skipped"));
        if (!Site.bOk) { ++Skipped; continue; }
        BuildFlagPost(Site.F,Site.Min,Site.Max,Site.Upstream,Index+1,Index,Batch,Scene);
        ++Built;
    }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP venue flag_posts built=%d skipped=%d"),Built,Skipped);
    FString ReportPath;
    if (FParse::Value(FCommandLine::Get(),TEXT("SimAppFlagPostReport="),ReportPath) && !ReportPath.IsEmpty())
    {
        FFileHelper::SaveStringToFile(FString::Printf(TEXT("built=%d\nskipped=%d\n"),Built,Skipped)+Report,*ReportPath);
    }
    return Built;
}
