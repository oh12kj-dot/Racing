// Visitor car parks, tent villages and flags behind the spectator banks (venue-liveliness stage 2,
// 2026-12-21). Included inside VenueFacilities.cpp's anonymous namespace after VenueTracksideCrowd.inl.
// Presentation only: no collision; nothing reaches the simulator. Switched off by -SimAppNoBackgroundFill
// (car parks and tents) and -SimAppNoVenueFlags (the flags).
//
// Sites lie 14..34 m behind the venue wall: beyond the spectators (1.8..4.2 m) and the fixed rigs (about
// 8 m behind the wall), and short of the woodland (trees at least 64 m from the centreline). They avoid the
// woodland belts (whose shrubs start nearer), the marshal huts and their service roads, and the flag posts.
// tools/check_trackside_crowd.py --fill checks the fixed rigs' rays to the cars against them.

struct FFillSite { const TCHAR* Wall; double From, To; double Near, Far; uint8 Kind; }; // Kind 0 car park, 1 tents
constexpr FFillSite FillSites[] = {
    {TEXT("main_straight_outer_after_sf"),200.0,470.0,14.0,26.0,1},
    {TEXT("eastern_straight_outer"),600.0,900.0,15.0,34.0,0},
    {TEXT("central_sector_outer"),1290.0,1370.0,14.0,26.0,1},
    {TEXT("central_sector_outer"),2440.0,2530.0,14.0,26.0,1},
    {TEXT("central_sector_outer"),2600.0,2760.0,15.0,34.0,0},
    {TEXT("central_sector_outer"),2900.0,3190.0,15.0,34.0,0},
    {TEXT("infield_perimeter"),2690.0,2790.0,14.0,26.0,1},
};

// Linear colours for parked cars: mostly white, grey and black, as in a real visitor car park.
const FLinearColor ParkedPaint[] = {
    {0.62f,0.62f,0.60f}, {0.60f,0.61f,0.60f}, {0.012f,0.012f,0.014f}, {0.20f,0.21f,0.22f}, {0.38f,0.39f,0.40f},
    {0.30f,0.02f,0.015f}, {0.015f,0.05f,0.20f}, {0.55f,0.50f,0.42f},
};
constexpr int32 ParkedPaints=UE_ARRAY_COUNT(ParkedPaint);

struct FFillOut
{
    FBatch Paint[ParkedPaints];
    FBatch Glass, Canvas, CanvasAccent, Poles;
    int32 Cars=0, Tents=0, SkippedGround=0, SkippedBank=0;
};

// Ground (cm) at a footprint, or NaN when the terrain under it is too uneven for a parked object.
double FillGround(const FVenueScene& Scene,const FFixture& F,double HalfX,double HalfY,double MaxStepM)
{
    double Low=TNumericLimits<double>::Max(), High=-TNumericLimits<double>::Max();
    for (double X : {-HalfX,0.0,HalfX})
        for (double Y : {-HalfY,0.0,HalfY})
        {
            const FVector P=F.Point(X,Y,0.0);
            const double Z=Scene.Height(P.X,P.Y);
            if (!FMath::IsFinite(Z) || Z<-1.0e8) { return std::numeric_limits<double>::quiet_NaN(); }
            Low=FMath::Min(Low,Z); High=FMath::Max(High,Z);
        }
    return High-Low>MaxStepM*100.0 ? std::numeric_limits<double>::quiet_NaN() : Low;
}

bool FillBlocked(double S,bool bLeft)
{
    using namespace VenueTrackside;
    // Marshal huts and their service roads (VenueFacilities Posts) and the flag-post booths.
    for (const double Hut : {1105.0,2565.0,3337.0})
        if (!bLeft && FMath::Abs(S-Hut)<32.0) { return true; }
    return NearFlagPost(S,bLeft,12.0);
}

// True when a footprint at arc length S lands on (or within Pad metres of) a grass spectator bank
// (VenueSpectatorBanks.h, docs/spectator-banks.md): the bank already dresses that ground.
bool OnSpectatorBank(const FTrackGeometry& Track,double S,const FVector& P,double Pad)
{
    if (!VenueSpectatorBanks::Enabled()) { return false; }
    const FVector C=Track.ToUe(S,0.0,0.0);
    const FVector Lat=Track.ToUe(S,1.0,0.0)-C;
    const double LenSq=Lat.SizeSquared();
    if (LenSq<1.0) { return false; }
    return VenueSpectatorBanks::OnBank(S,FVector::DotProduct(P-C,Lat)/LenSq,Pad);
}

// A parked hatchback/saloon: body, cabin and glass band, 4.4 x 1.8 m, long axis across the row.
void ParkedCar(FFillOut& Out,const FFixture& F,uint32 Key)
{
    FBatch& Body=Out.Paint[static_cast<int32>(CrowdUnit(Key+1)*ParkedPaints*0.9999)];
    const double L=2.05+0.25*CrowdUnit(Key+2), W=0.88+0.06*CrowdUnit(Key+3);
    F.Box(Body,-W,W,-L,L,0.18,0.82);
    F.Box(Body,-W+0.08,W-0.08,-L*0.45,L*0.40,0.82,1.38+0.12*CrowdUnit(Key+4));
    F.Box(Out.Glass,-W+0.06,W-0.06,-L*0.47,L*0.42,0.88,1.28);
    F.Box(Out.Poles,-W+0.05,W-0.05,-L+0.05,L-0.05,0.0,0.18); // tyres and shadowed sill
    ++Out.Cars;
}

// A 5 x 5 m event tent: canvas roof (a low pyramid), valance and four posts. Accent canvas on some.
void EventTent(FFillOut& Out,const FFixture& F,uint32 Key,TArray<FVector>& FlagFeet)
{
    const double R=2.5, Eave=2.35, Peak=3.30;
    FBatch& Roof=CrowdUnit(Key+5)<0.35 ? Out.CanvasAccent : Out.Canvas;
    for (double X : {-R,R})
        for (double Y : {-R,R})
            F.Box(Out.Poles,X-0.04,X+0.04,Y-0.04,Y+0.04,0.0,Eave);
    const FVector Top=F.Point(0.0,0.0,Peak);
    const FVector C[4]={F.Point(-R,-R,Eave),F.Point(R,-R,Eave),F.Point(R,R,Eave),F.Point(-R,R,Eave)};
    for (int32 I=0; I<4; ++I)
    {
        const FVector& A=C[I];
        const FVector& B=C[(I+1)%4];
        Roof.Quad(A,B,Top,Top);
        Roof.Quad(A,B,B-FVector(0,0,30.0),A-FVector(0,0,30.0)); // valance
    }
    if (CrowdUnit(Key+6)<0.5) { FlagFeet.Add(F.Point(R+0.3,R+0.3,0.0)); }
    ++Out.Tents;
}

void BuildBackgroundFill(const FTrackGeometry& Track,const FVenueScene& Scene,FFillOut& Out,TArray<FVector>& FlagFeet)
{
    for (int32 I=0; I<UE_ARRAY_COUNT(FillSites); ++I)
    {
        const FFillSite& Site=FillSites[I];
        const FVenueWall* Wall=Track.VenueWalls.FindByPredicate([&](const FVenueWall& W) { return W.Id==Site.Wall; });
        if (!Wall) { continue; }
        const double Pitch=Site.Kind==0 ? 2.7 : 7.5;      // along the wall
        const double Row=Site.Kind==0 ? 6.0 : 7.5;        // between rows, away from the wall
        int32 Step=0;
        for (double S=Site.From; S<Site.To; S+=Pitch, ++Step)
        {
            if (FillBlocked(S,Wall->bLeft)) { continue; }
            int32 RowIndex=0;
            for (double Depth=Site.Near; Depth<=Site.Far; Depth+=Row, ++RowIndex)
            {
                const uint32 Key=static_cast<uint32>(I*7919+Step*131+RowIndex*17)+5003u;
                // Car parks fill unevenly; tent villages leave gaps between groups.
                if (CrowdUnit(Key)>(Site.Kind==0 ? 0.72 : 0.58)) { continue; }
                FVector Foot, In;
                if (!CrowdWallFoot(*Wall,S,Foot,In)) { continue; }
                const FVector P=Foot-In*(100.0*Depth);
                if (OnSpectatorBank(Track,S,P,6.0)) { ++Out.SkippedBank; continue; }
                const FVector Along=FVector::CrossProduct(FVector::UpVector,In).GetSafeNormal();
                FFixture F{P,Along,In};
                const double Ground=FillGround(Scene,F,Site.Kind==0 ? 1.0 : 2.6,Site.Kind==0 ? 2.3 : 2.6,
                    Site.Kind==0 ? 0.6 : 0.9);
                if (!FMath::IsFinite(Ground)) { ++Out.SkippedGround; continue; }
                F.Origin.Z=Ground;
                if (Site.Kind==0) { ParkedCar(Out,F,Key); }
                else { EventTent(Out,F,Key,FlagFeet); }
            }
        }
    }
}

// Poles and flags: at the tents, along the back of the main-straight stands and on the first-bend terrace.
void BuildVenueFlags(const FTrackGeometry& Track,const FVenueScene& Scene,FBatch* Static,const TArray<FVector>& TentFeet,FVenueFlagCloth& Cloth)
{
    // One prevailing wind for the whole venue, roughly across the main straight.
    const FVector Wind=(Track.ToUe(3990.0,-60.0)-Track.ToUe(3990.0,0.0)).GetSafeNormal2D()
        +0.55*(Track.ToUe(3995.0,0.0)-Track.ToUe(3985.0,0.0)).GetSafeNormal2D();
    const int32 Colours[]={Orange,Blue,Trim,WhiteClad,Stripe,Orange,Blue};
    TArray<FVector> Feet=TentFeet;
    // Behind the main-straight stands (fixtures at t=-32; the stands are 12.7 m deep) and at the terrace.
    for (double S=3900.0; S<=4140.0; S+=16.0) { Feet.Add(Track.ToUe(FMath::Fmod(S,Track.Length),-48.0)); }
    for (const double X : {-15.5,-5.6,5.6,15.5}) { Feet.Add(Track.ToUe(144.0+X,-40.5)); }
    for (int32 I=0; I<Feet.Num(); ++I)
    {
        FVector Foot=Feet[I];
        const double FootZ=Scene.Height(Foot.X,Foot.Y);
        if (!FMath::IsFinite(FootZ) || FootZ<-1.0e8) { continue; }
        Foot.Z=FootZ;
        const uint32 Key=static_cast<uint32>(I)*2246822519u+3266489917u;
        const double Pole=6.0+1.5*CrowdUnit(Key);
        const FFixture F{Foot,FVector::ForwardVector,FVector::RightVector};
        F.Box(Static[Steel],-0.035,0.035,-0.035,0.035,0.0,Pole);
        F.Box(Static[Steel],-0.06,0.06,-0.06,0.06,Pole,Pole+0.08);
        const double W=1.5+0.4*CrowdUnit(Key+1);
        Cloth.Add(F.Point(0.0,0.0,Pole-0.10)+Wind.GetSafeNormal2D()*4.0,Wind,W,W*0.62,
            static_cast<float>(CrowdUnit(Key+2)*6.2831853),Colours[I%UE_ARRAY_COUNT(Colours)]);
    }
}

int32 FlagCount(const FVenueFlagCloth& Cloth) { return Cloth.Flags.Num(); }
