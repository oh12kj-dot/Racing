// Included beside FStrip in TrackMesh.cpp. These sections are visual-only and
// inherit the exact authored wall path. No geometry is sent to the simulator.
enum class EBarrierFinish : uint8 { Legacy, Grandstand, PitOuter, Hairpin, FastRail, Perimeter, Divider };
enum EBarrierPart { Concrete, ConcreteAlt, Joint, Steel, Wire, Rubber, Sidewall, Mount, Paint, RailFace, RailShade, RailReflect,
                    BannerBlue, BannerRed, BannerAmber, BannerLight,
                    SponsorWhite, SponsorBlack, SponsorYellow, SponsorGreen, SponsorOrange, SponsorPurple, SponsorTeal,
                    BarrierPartCount };

// Barrier part for each sponsor colour slot (VenueSponsors.h).
constexpr EBarrierPart SponsorPart[VenueSponsors::SlotCount] = {
    BannerBlue, BannerRed, BannerAmber, SponsorWhite, SponsorBlack, SponsorYellow, SponsorGreen, SponsorOrange,
    SponsorPurple, SponsorTeal };

EBarrierFinish BarrierFinish(const FVenueWall& Wall,bool bEnabled)
{
    if (!bEnabled) { return EBarrierFinish::Legacy; }
    if (Wall.Id.StartsWith(TEXT("main_straight_outer_"))) { return EBarrierFinish::Grandstand; }
    if (Wall.Id.StartsWith(TEXT("pit_outer_"))) { return EBarrierFinish::PitOuter; }
    if (Wall.Id == TEXT("fast_left_outside")) { return EBarrierFinish::FastRail; }
    if (Wall.Id == TEXT("hairpin_outside")) { return EBarrierFinish::Hairpin; }
    if (Wall.Id.StartsWith(TEXT("pit_divider_"))) { return EBarrierFinish::Divider; }
    return EBarrierFinish::Perimeter;
}

FVenueWallPoint WallSample(const FVenueWall& Wall,double S)
{
    int32 Lo=0, Hi=Wall.Points.Num()-1;
    while (Hi-Lo>1)
    {
        const int32 M=(Lo+Hi)/2;
        if (Wall.Points[M].S<=S) { Lo=M; }
        else { Hi=M; }
    }
    const FVenueWallPoint& A=Wall.Points[Lo];
    const FVenueWallPoint& B=Wall.Points[Hi];
    const double U=FMath::Clamp((S-A.S)/(B.S-A.S),0.0,1.0);
    return {FMath::Lerp(A.Bottom,B.Bottom,U),FMath::Lerp(A.Top,B.Top,U),
            FMath::Lerp(A.Inward,B.Inward,U),S};
}
FVector WallIn(const FVenueWallPoint& P) { return UeVec(P.Inward).GetSafeNormal2D(); }

FVector WallPt(const FVenueWallPoint& P,double H,double Depth)
{
    return FMath::Lerp(UePos(P.Bottom),UePos(P.Top),H)+100.0*Depth*(-WallIn(P));
}

void DressQuad(FStrip& Part,const FVector& A,const FVector& B,const FVector& C,const FVector& D,
               const FVector& N)
{
    Part.AddQuad(A,B,C,D,N,N);
}

// General rail/post, cross section in cm. A long repeating run stays welded
// visually because each cross-section is aligned to its own wall normal.
void DressBeam(FStrip& Part,const FVector& A,const FVector& B,FVector Side,double HalfSide,double HalfDepth)
{
    const FVector Along=(B-A).GetSafeNormal();
    Side=(Side-Along*FVector::DotProduct(Side,Along)).GetSafeNormal();
    const FVector Up=FVector::CrossProduct(Along,Side).GetSafeNormal();
    if (Side.IsNearlyZero() || Up.IsNearlyZero()) { return; }
    const FVector X=HalfSide*Side,Y=HalfDepth*Up;
    const FVector Ring[] = {-X-Y,X-Y,X+Y,-X+Y};
    const FVector Norms[] = {-Up,Side,Up,-Side};
    for (int32 I=0; I<4; ++I)
    {
        const int32 J=(I+1)%4;
        DressQuad(Part,A+Ring[I],A+Ring[J],B+Ring[I],B+Ring[J],Norms[I]);
    }
    DressQuad(Part,A+Ring[0],A+Ring[1],A+Ring[3],A+Ring[2],-Along);
    DressQuad(Part,B+Ring[0],B+Ring[1],B+Ring[3],B+Ring[2],Along);
}

double RecessAt(const FVenueWall& Wall,double S)
{
    return 0.68*FMath::Clamp(FMath::Min(S-Wall.Points[0].S,Wall.Points.Last().S-S)/1.7,0.0,1.0);
}

void DressPanel(const FVenueWall& Wall,const FVenueWallPoint& A,const FVenueWallPoint& B,
                bool bHairpin,double CrownDepth,double FootDepth,FStrip (&Parts)[BarrierPartCount])
{
    const double D0=bHairpin ? RecessAt(Wall,A.S) : 0.0;
    const double D1=bHairpin ? RecessAt(Wall,B.S) : 0.0;
    const FVector In0=WallIn(A), In1=WallIn(B), Up=FVector::UpVector;
    const FVector A0=WallPt(A,0.0,D0), A1=WallPt(A,1.0,D0), B0=WallPt(B,0.0,D1), B1=WallPt(B,1.0,D1);
    const FVector AR=WallPt(A,1.0,D0+CrownDepth), BR=WallPt(B,1.0,D1+CrownDepth);
    const FVector AL=WallPt(A,0.0,D0+FootDepth)-Up*62.0, BL=WallPt(B,0.0,D1+FootDepth)-Up*62.0;
    const double Mid=(A.S+B.S)*0.5;
    FStrip& Face=Parts[FMath::FloorToInt(Mid/6.0)%3==1 ? ConcreteAlt : Concrete];
    // Preserve the straight/pit front plane, including its height. Under the
    // old base, extend the slab down to meet the lower visual terrain.
    Face.AddQuad(A0,A1,B0,B1,In0,In1);
    Parts[ConcreteAlt].AddQuad(A0-Up*68.0,A0,B0-Up*68.0,B0,In0,In1);
    Parts[Concrete].AddQuad(A1,AR,B1,BR,Up,Up);
    Parts[ConcreteAlt].AddQuad(AR,AL,BR,BL,-In0,-In1);
    Parts[ConcreteAlt].AddQuad(AL,A0-Up*68.0,BL,B0-Up*68.0,-Up,-Up);
}

// Twelve sides, a real opening at the top and a small band between
// the sidewall and tread. Rotation places an outer vertex at the closest
// point while keeping clearance through curved joins.
void DressTyre(FStrip& Tread,FStrip& Side,const FVector& Base,const FVector& In,double H)
{
    constexpr int32 Sides=12;
    constexpr double Radius=35.0;
    const FVector Up=FVector::UpVector, Along=FVector::CrossProduct(Up,In);
    const FVector O=Base+H*Up;
    for (int32 I=0; I<Sides; ++I)
    {
        const double A=2.0*UE_PI*I/Sides,B=2.0*UE_PI*(I+1)/Sides;
        const FVector R=FMath::Cos(A)*In+FMath::Sin(A)*Along;
        const FVector Q=FMath::Cos(B)*In+FMath::Sin(B)*Along;
        const FVector N=(R+Q).GetSafeNormal();
        DressQuad(Tread,O+Radius*R+4.0*Up,O+Radius*R+21.0*Up,
                        O+Radius*Q+4.0*Up,O+Radius*Q+21.0*Up,N);
        DressQuad(Side,O+Radius*R+21.0*Up,O+31.0*R+25.0*Up,
                       O+Radius*Q+21.0*Up,O+31.0*Q+25.0*Up,(N+Up).GetSafeNormal());
        DressQuad(Side,O+31.0*R+25.0*Up,O+18.0*R+25.0*Up,
                       O+31.0*Q+25.0*Up,O+18.0*Q+25.0*Up,Up);
        DressQuad(Side,O+18.0*R+25.0*Up,O+18.0*R,
                       O+18.0*Q+25.0*Up,O+18.0*Q,-N);
        DressQuad(Side,O+Radius*R+4.0*Up,O+31.0*R,
                       O+Radius*Q+4.0*Up,O+31.0*Q,(N-Up).GetSafeNormal());
    }
}

struct FBarrierDressStats
{
    int32 Main=0, Pit=0, Hairpin=0, Posts=0, Tyres=0, Signs=0;
    int32 FastRail=0, RailPosts=0, RailJoints=0, RailMarkers=0, RailEnds=0;
    int32 Perimeter=0, Dividers=0, MountedPanels=0, CatchFence=0, TyreRuns=0, Banners=0;
    int32 SponsorBanners=0, SponsorPlaques=0, SponsorRects=0;
    double FenceMetres=0.0, TyreBeltMetres=0.0;
};

// The fence, banners and tyres added by the trackside-furniture pass live outside the lap-long barrier
// mesh: in 250 m cells, so each cell is frustum culled and drawn only when near, and without shadows
// (a 1.8 cm picket gains nothing from a shadow pass). Cells hold one strip per barrier part.
struct FFurniture
{
    static constexpr double CellM=250.0;
    TMap<int32,TArray<FStrip>> Cells;
    FStrip* At(double S)
    {
        TArray<FStrip>& Cell=Cells.FindOrAdd(FMath::FloorToInt(S/CellM));
        if (Cell.IsEmpty()) { Cell.SetNum(BarrierPartCount); }
        return Cell.GetData();
    }
};

#include "VenueFastRail.inl"


// Tall catch fences where a car leaving the road at speed would otherwise meet bare
// concrete: the outside of the fast bend and the run-off bends. Visual only, on top of the
// authored wall; posts, three cables and thin pickets, like the grandstand fence but 3.4 m.
struct FCatchZone { const TCHAR* Wall; double From, To; };
// Chosen from where the broadcast cameras actually spend their time (docs/trackside-furniture.md): the
// long sweeper run, the hairpin and its approach/exit, and the eastern straight were bare concrete.
constexpr FCatchZone CatchZones[] = {
    {TEXT("fast_left_outside"),980.0,1270.0}, {TEXT("central_sector_outer"),1430.0,1600.0},
    {TEXT("central_sector_outer"),1825.0,1995.0}, {TEXT("infield_perimeter"),1980.0,2090.0},
    {TEXT("central_sector_outer"),2320.0,2500.0}, {TEXT("central_sector_outer"),2820.0,2920.0},
    {TEXT("infield_perimeter"),3510.0,3580.0},
};
// Added zones (switched off together by -SimAppNoTracksideFurniture, with the banners and flag posts).
constexpr FCatchZone CatchZonesAdded[] = {
    {TEXT("central_sector_outer"),1270.0,1430.0}, {TEXT("central_sector_outer"),1600.0,1825.0},
    {TEXT("central_sector_outer"),3180.0,3300.0}, {TEXT("final_approach_outer"),3355.0,3440.0},
    {TEXT("eastern_straight_outer"),560.0,980.0},
    {TEXT("infield_perimeter"),1430.0,1980.0},     {TEXT("infield_perimeter"),3180.0,3510.0},
};
bool TracksideFurnitureEnabled()
{
    static const bool bOn=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoTracksideFurniture"));
    return bOn;
}


// A 0.85 m banner between two fence posts: a coloured field with a pale band, two sides, hung at 2.3 m.
// Viewer's right for someone on the track facing the wall (looking along -In).
FVector WallReadRight(const FVector& In) { return -FVector::CrossProduct(FVector::UpVector,In).GetSafeNormal(); }

void DressBanner(const FVenueWall& Wall,double S0,double S1,int32 Index,FStrip* Parts,FBarrierDressStats& Stats)
{
    constexpr double Z0=230.0, Z1=315.0, Depth=0.30;
    const EBarrierPart Field[]={BannerBlue,BannerRed,BannerAmber};
    const FVenueWallPoint A=WallSample(Wall,S0), B=WallSample(Wall,S1);
    const FVector LA=WallPt(A,1.0,Depth)+FVector(0,0,Z0), LB=WallPt(B,1.0,Depth)+FVector(0,0,Z0);
    const FVector UA=LA+FVector(0,0,Z1-Z0), UB=LB+FVector(0,0,Z1-Z0);
    const FVector In0=WallIn(A), In1=WallIn(B);
    if (VenueSponsors::Enabled())
    {
        // A fictional sponsor's field with its emblem and wordmark on the track side. Consecutive banners
        // (14 m apart on a zone) carry consecutive sponsors.
        const VenueSponsors::FSponsor& Sponsor=VenueSponsors::Pick(FMath::FloorToInt(S0/14.0)+(Wall.bLeft ? 4 : 0));
        Parts[SponsorPart[Sponsor.Field]].AddQuad(LA,UA,LB,UB,In0,In1);
        const FVector In=(In0+In1).GetSafeNormal2D();
        const bool bForward=FVector::DotProduct(LB-LA,WallReadRight(In))>=0.0;
        const FVector From=bForward ? LA : LB, To=bForward ? LB : LA;
        const double Width=FVector::Dist(LA,LB)/100.0;
        const FVector Over=In*0.8;
        const auto Map=[&](double X,double Z) { return FMath::Lerp(From,To,X/Width)+FVector(0,0,100.0*Z)+Over; };
        const bool bDrawn=VenueSponsors::Layout(Sponsor,Width,(Z1-Z0)/100.0,0.55,
            [&](VenueSponsors::ESlot Slot,double X0,double X1,double R0,double R1)
            {
                Parts[SponsorPart[Slot]].AddQuad(Map(X0,R0),Map(X0,R1),Map(X1,R0),Map(X1,R1),In,In);
                ++Stats.SponsorRects;
            });
        Stats.SponsorBanners+=bDrawn ? 1 : 0;
        ++Stats.Banners;
        return;
    }
    Parts[Field[Index%3]].AddQuad(LA,UA,LB,UB,In0,In1);
    const FVector Over=In0*0.6;
    Parts[BannerLight].AddQuad(LA+FVector(0,0,Z1-Z0-17.0)+Over,UA+Over,LB+FVector(0,0,Z1-Z0-17.0)+Over,UB+Over,In0,In1);
    ++Stats.Banners;
}

void DressCatchFences(const FVenueWall& Wall,FStrip (&Base)[BarrierPartCount],FFurniture& Furniture,FBarrierDressStats& Stats)
{
    constexpr double Gap=3.5, Height=340.0, Depth=0.35;
    // A fixed broadcast rig looks over the barrier from 30 m back, so a fence closer than 70 m to it on its
    // own side would fill the foreground; added fence leaves that window open, as a camera pit does.
    constexpr double RigWindow=70.0, BannerWindow=100.0;
    const double Start=Wall.Points[0].S, End=Wall.Points.Last().S;
    const auto DressZone=[&](const FCatchZone& Zone,bool bAdded)
    {
        if (Wall.Id!=Zone.Wall) { return; }
        const double Z0=FMath::Max(Zone.From,Start+1.0), Z1=FMath::Min(Zone.To,End-1.0);
        if (Z1<=Z0) { return; }
        for (double S=Z0; S<Z1; S+=Gap)
        {
            if (bAdded && VenueTrackside::NearRig(S+Gap*0.5,Wall.bLeft,RigWindow)) { continue; }
            // Also where a rig looks across the track or the hairpin island at cars through this bank.
            if (bAdded && VenueTrackside::SightCleared(S+Gap*0.5,Wall.bLeft,false)) { continue; }
            FStrip* Parts=bAdded ? Furniture.At(S+Gap*0.5) : Base;
            const FVenueWallPoint P=WallSample(Wall,S);
            const FVector In=WallIn(P);
            const FVector Along=FVector::CrossProduct(FVector::UpVector,In);
            const FVector Top=WallPt(P,1.0,Depth);
            DressBeam(Parts[Mount],Top-FVector(0,0,3),Top+FVector(0,0,10),Along,10,7);
            DressBeam(Parts[Steel],Top,Top+FVector(0,0,Height),Along,5.0,4.5);
            const FVector TopNext=WallPt(WallSample(Wall,FMath::Min(S+Gap,Z1)),1.0,Depth);
            for (const double H : {110.0,225.0,Height})
                if (FVector::DistSquared(Top,TopNext)>25.0)
                    DressBeam(Parts[Steel],Top+FVector(0,0,H),TopNext+FVector(0,0,H),In,0.8,0.8);
            for (double X=0.5; X<Gap && S+X<Z1; X+=0.5)
            {
                const FVenueWallPoint W=WallSample(Wall,S+X);
                const FVector B=WallPt(W,1.0,Depth);
                const FVector V=FVector::CrossProduct(FVector::UpVector,WallIn(W))*0.9;
                DressQuad(Parts[Wire],B-V,B+V,B+FVector(0,0,Height-4)-V,B+FVector(0,0,Height-4)+V,WallIn(W));
            }
            // Sponsor-style mesh banner on every fourth bay, on the track side of the posts. Banners are
            // opaque, so none stand within 100 m of a broadcast rig on the same side.
            const int32 Bay=FMath::FloorToInt((S-Z0)/Gap);
            if (TracksideFurnitureEnabled() && Bay%4==1 && S+Gap<Z1-6.0 && S>Z0+6.0
                && !VenueTrackside::NearRig(S+Gap*0.5,Wall.bLeft,BannerWindow)
                && !VenueTrackside::SightCleared(S+Gap*0.5,Wall.bLeft,true))
                DressBanner(Wall,S+0.25,S+Gap-0.25,Bay/4,Furniture.At(S+Gap*0.5),Stats);
            Stats.FenceMetres+=Gap;
        }
        ++Stats.CatchFence;
    };
    for (const FCatchZone& Zone : CatchZones) { DressZone(Zone,false); }
    if (TracksideFurnitureEnabled()) { for (const FCatchZone& Zone : CatchZonesAdded) { DressZone(Zone,true); } }
}

// Tyre walls in front of the concrete at the run-off bends (three high, nearest the road).
constexpr FCatchZone TyreZones[] = {
    {TEXT("central_sector_outer"),1475.0,1560.0}, {TEXT("central_sector_outer"),2850.0,2900.0},
    {TEXT("central_sector_outer"),2340.0,2400.0}, {TEXT("infield_perimeter"),3525.0,3565.0},
};
constexpr FCatchZone TyreZonesAdded[] = {
    {TEXT("central_sector_outer"),3235.0,3300.0}, {TEXT("final_approach_outer"),3355.0,3395.0},
};

// A conveyor-belt cover in front of a tyre wall, as at real circuits: sponsor fields 6 m long, the wordmark
// on every other one. Depth is the belt plane (m, negative = towards the track), Height its top (m).
// Parts picks the strip set for a station (the lap-long barrier or a furniture cell).
template<class PartsAt>
void DressTyreBelt(const FVenueWall& Wall,double Z0,double Z1,double Depth,double Height,PartsAt&& At,FBarrierDressStats& Stats)
{
    if (!VenueSponsors::Enabled() || Z1-Z0<1.0) { return; }
    constexpr double Step=0.74, Segment=6.0;
    const auto Pt=[&](double S,double Z) { return WallPt(WallSample(Wall,S),0.0,Depth)+FVector(0,0,2.0+100.0*Z); };
    for (double S=Z0; S<Z1-0.01; S+=Step)
    {
        const double E=FMath::Min(S+Step,Z1);
        const VenueSponsors::FSponsor& Sponsor=VenueSponsors::Pick(FMath::FloorToInt(S/Segment)*3+(Wall.bLeft ? 1 : 2));
        const FVector InA=WallIn(WallSample(Wall,S)), InB=WallIn(WallSample(Wall,E));
        At(S)[SponsorPart[Sponsor.Field]].AddQuad(Pt(S,0.0),Pt(S,Height),Pt(E,0.0),Pt(E,Height),InA,InB);
        Stats.TyreBeltMetres+=E-S;
    }
    // Wordmarks: one per even segment that lies wholly inside the run.
    for (int32 K=FMath::CeilToInt(Z0/Segment); (K+1)*Segment<=Z1; ++K)
    {
        if (K%2!=0) { continue; }
        const double S0=K*Segment, S1=S0+Segment;
        const VenueSponsors::FSponsor& Sponsor=VenueSponsors::Pick(K*3+(Wall.bLeft ? 1 : 2));
        const FVector In=WallIn(WallSample(Wall,0.5*(S0+S1)));
        const bool bForward=FVector::DotProduct(Pt(S1,0.0)-Pt(S0,0.0),WallReadRight(In))>=0.0;
        const FVector Over=In*0.7;
        VenueSponsors::Layout(Sponsor,Segment,Height-0.04,0.34,
            [&](VenueSponsors::ESlot Slot,double X0,double X1,double R0,double R1)
            {
                const double A=bForward ? S0+X0 : S1-X1, B=bForward ? S0+X1 : S1-X0;
                // The cover is flat chords of Step metres, so on a bend it stands proud of the wall curve.
                // Cut each letter rectangle at the chord joints and lay it on those same chords.
                for (double P=A; P<B-1e-6;)
                {
                    const double C0=Z0+FMath::FloorToDouble((P-Z0)/Step+1e-6)*Step;
                    const double C1=FMath::Min(C0+Step,Z1);
                    const double Q=FMath::Min(B,C0+Step);
                    const auto OnCover=[&](double S,double Z) { return FMath::Lerp(Pt(C0,Z),Pt(C1,Z),(S-C0)/(C1-C0))+Over; };
                    At(C0)[SponsorPart[Slot]].AddQuad(OnCover(P,R0),OnCover(P,R1),OnCover(Q,R0),OnCover(Q,R1),In,In);
                    P=Q;
                }
                ++Stats.SponsorRects;
            });
    }
}

void DressTyreRuns(const FVenueWall& Wall,FStrip (&Base)[BarrierPartCount],FFurniture& Furniture,FBarrierDressStats& Stats)
{
    const double Start=Wall.Points[0].S, End=Wall.Points.Last().S;
    const auto Run=[&](const FCatchZone& Zone,bool bAdded)
    {
        if (Wall.Id!=Zone.Wall) { return; }
        const double Z0=FMath::Max(Zone.From,Start+1.0), Z1=FMath::Min(Zone.To,End-1.0);
        for (double S=Z0; S<Z1; S+=0.74)
        {
            FStrip* Parts=bAdded ? Furniture.At(S) : Base;
            const FVenueWallPoint P=WallSample(Wall,S);
            const FVector Origin=WallPt(P,0.0,-0.42)+FVector(0,0,1);
            for (int32 Row=0; Row<3; ++Row)
            {
                DressTyre(Parts[Rubber],Parts[Sidewall],Origin,WallIn(P),26.5*Row);
                ++Stats.Tyres;
            }
        }
        if (Z1>Z0) { ++Stats.TyreRuns; }
        // Three rows of 35 cm tyres centred 0.42 m out: the belt stands just in front of the treads.
        DressTyreBelt(Wall,Z0,Z1,-0.79,0.80,[&](double S) { return bAdded ? Furniture.At(S) : Base; },Stats);
    };
    for (const FCatchZone& Zone : TyreZones) { Run(Zone,false); }
    if (TracksideFurnitureEnabled()) { for (const FCatchZone& Zone : TyreZonesAdded) { Run(Zone,true); } }
}

void DressBarrier(const FVenueWall& Wall,EBarrierFinish Kind,FStrip (&Parts)[BarrierPartCount],
                  FFurniture& Furniture,FBarrierDressStats& Stats)
{
    if (Kind==EBarrierFinish::Legacy) { return; }
    DressCatchFences(Wall,Parts,Furniture,Stats);
    DressTyreRuns(Wall,Parts,Furniture,Stats);
    if (Kind==EBarrierFinish::FastRail) { DressFastRail(Wall,Parts,Stats); return; }
    const bool bHairpin=Kind==EBarrierFinish::Hairpin;
    const bool bFence=Kind==EBarrierFinish::Grandstand;
    const bool bDivider=Kind==EBarrierFinish::Divider;
    const bool bPerimeter=Kind==EBarrierFinish::Perimeter;
    // The two-sided pit divider leaves the racing-side surface untouched.
    // Use a slim cap on the pit side, rather than a full-width foundation.
    const double CrownDepth=bDivider ? 0.15 : 0.38;
    const double FootDepth=bDivider ? 0.23 : 0.59;
    const double Start=Wall.Points[0].S, End=Wall.Points.Last().S;
    for (int32 I=1; I<Wall.Points.Num(); ++I)
    {
        const FVenueWallPoint& A=Wall.Points[I-1];
        const FVenueWallPoint& B=Wall.Points[I];
        DressPanel(Wall,A,B,bHairpin,CrownDepth,FootDepth,Parts);
        if (bFence)
        {
            // Junctions conform to the same geometry on each bank of start/finish.
            for (const double Z : {45.0,105.0})
            {
                const FVector P=WallPt(A,1.0,0.25)+FVector(0,0,Z);
                const FVector Q=WallPt(B,1.0,0.25)+FVector(0,0,Z);
                // Avoid beams shorter than their thickness at repeated splice stations.
                if (FVector::DistSquared(P,Q)>6.25)
                    DressBeam(Parts[Steel],P,Q,WallIn(A),2.25,2.25);
            }
        }
    }
    // Enclose exposed ends. The start/finish has exact adjacent matching
    // profiles and does not need two overlapping caps.
    for (const FVenueWallPoint* P : {&Wall.Points[0],&Wall.Points.Last()})
    {
        if ((Wall.Id.EndsWith(TEXT("before_sf")) && P->S==End) ||
            (Wall.Id.EndsWith(TEXT("after_sf")) && P->S==Start)) { continue; }
        const FVector N=FVector::CrossProduct(FVector::UpVector,WallIn(*P))*(P->S==Start ? 1.0 : -1.0);
        DressQuad(Parts[ConcreteAlt],WallPt(*P,0.0,0.0),WallPt(*P,1.0,0.0),
                  WallPt(*P,0.0,FootDepth),WallPt(*P,1.0,CrownDepth),N);
    }
    if (bHairpin)
    {
        ++Stats.Hairpin;
        // Use arc length on the wall (not the track centreline) so pad
        // spacing stays consistent at the wide-radius outside of the turn.
        double Carry=0.0;
        for (int32 I=1; I<Wall.Points.Num(); ++I)
        {
            const FVenueWallPoint& A=Wall.Points[I-1];
            const FVenueWallPoint& B=Wall.Points[I];
            const double Len=FVector::Dist2D(UePos(A.Bottom),UePos(B.Bottom))/100.0;
            if (Len<1e-6) { continue; }
            while (Carry<=Len)
            {
                const double S=FMath::Lerp(A.S,B.S,Carry/Len);
                if (S>=Start+2.0 && S<=End-2.0)
                {
                    const FVenueWallPoint P=WallSample(Wall,S);
                    const FVector Origin=WallPt(P,0.0,0.45)+FVector(0,0,1);
                    for (int32 Row=0; Row<4; ++Row)
                    {
                        DressTyre(Parts[Rubber],Parts[Sidewall],Origin,WallIn(P),26.5*Row);
                        ++Stats.Tyres;
                    }
                }
                Carry+=0.74;
            }
            Carry-=Len;
        }
        // Four rows centred 0.45 m behind the original face (the hairpin wall is recessed).
        DressTyreBelt(Wall,Start+2.0,End-2.0,0.08,1.06,[&](double) { return Parts; },Stats);
        return;
    }

    if (bFence) { ++Stats.Main; }
    else if (bPerimeter) { ++Stats.Perimeter; }
    else if (bDivider) { ++Stats.Dividers; }
    else { ++Stats.Pit; }
    for (double S=Start+0.95; S<End-0.50; S+=bFence ? 4.0 : 6.0)
    {
        const FVenueWallPoint P=WallSample(Wall,S);
        const FVector In=WallIn(P);
        const FVector Along=FVector::CrossProduct(FVector::UpVector,In);
        if (bFence)
        {
            const FVector Top=WallPt(P,1.0,0.25);
            DressBeam(Parts[Mount],Top-FVector(0,0,3),Top+FVector(0,0,8),Along,10,6);
            DressBeam(Parts[Steel],Top,Top+FVector(0,0,112),Along,4.3,3.8);
            ++Stats.Posts;
            // Cable mesh: upright pickets and the narrow mid/top rails.
            for (double X=0.46; X<3.95 && S+X<End-0.15; X+=0.46)
            {
                const FVenueWallPoint W=WallSample(Wall,S+X);
                const FVector B=WallPt(W,1.0,0.25);
                const FVector V=FVector::CrossProduct(FVector::UpVector,WallIn(W))*1.05;
                DressQuad(Parts[Wire],B-V,B+V,B+FVector(0,0,103)-V,B+FVector(0,0,103)+V,WallIn(W));
            }
        }
        // Concrete construction seams are painted within 4 mm of the face.
        const FVenueWallPoint A=WallSample(Wall,S-0.021), B=WallSample(Wall,S+0.021);
        Parts[Joint].AddQuad(WallPt(A,0.03,-0.004),WallPt(A,0.98,-0.004),
            WallPt(B,0.03,-0.004),WallPt(B,0.98,-0.004),WallIn(A),WallIn(B));
    }

    // A small, grounded sector plaque every 28 m. No high, freestanding sign
    // is added in the driver's or spectator's view. Depth is paint scale.
    // Put the former advertisement panels below the wall crown, split
    // along that surface so they cannot cut across a curved barrier.
    if(bDivider || (bPerimeter && !Wall.bKeepLegacyBoards)) { return; }
    for (double S=Start+13.0; S<End-5.0; S+=bPerimeter ? 42.0 : 28.0)
    {
        auto Decal=[&](FStrip& P,double X0,double X1,double Z0,double Z1,double Depth)
        {
            const int32 Num=FMath::Max(1,FMath::CeilToInt((X1-X0)/0.30));
            for (int32 I=0; I<Num; ++I)
            {
                const FVenueWallPoint A=WallSample(Wall,S+FMath::Lerp(X0,X1,static_cast<double>(I)/Num));
                const FVenueWallPoint B=WallSample(Wall,S+FMath::Lerp(X0,X1,static_cast<double>(I+1)/Num));
                P.AddQuad(WallPt(A,Z0,Depth),WallPt(A,Z1,Depth),WallPt(B,Z0,Depth),WallPt(B,Z1,Depth),
                    WallIn(A),WallIn(B));
            }
        };
        Decal(Parts[Mount],-2.10,2.10,0.30,0.77,-0.010);
        if (VenueSponsors::Enabled())
        {
            // The plaque carries a fictional sponsor: field, emblem and wordmark, read from the track.
            const VenueSponsors::FSponsor& Sponsor=VenueSponsors::Pick(FMath::FloorToInt(S/28.0)+(Wall.bLeft ? 7 : 0));
            Decal(Parts[SponsorPart[Sponsor.Field]],-1.98,1.98,0.36,0.71,-0.016);
            const FVenueWallPoint P=WallSample(Wall,S);
            const double WallM=FMath::Max(0.5,FVector3d::Dist(P.Top,P.Bottom));
            const bool bForward=FVector::DotProduct(WallPt(WallSample(Wall,S+1.0),0.5,0.0)-WallPt(WallSample(Wall,S-1.0),0.5,0.0),
                WallReadRight(WallIn(P)))>=0.0;
            const bool bDrawn=VenueSponsors::Layout(Sponsor,3.96,(0.71-0.36)*WallM,0.26,
                [&](VenueSponsors::ESlot Slot,double X0,double X1,double R0,double R1)
                {
                    const double A=bForward ? -1.98+X0 : 1.98-X1, B=bForward ? -1.98+X1 : 1.98-X0;
                    Decal(Parts[SponsorPart[Slot]],A,B,0.36+R0/WallM,0.36+R1/WallM,-0.022);
                    ++Stats.SponsorRects;
                });
            Stats.SponsorPlaques+=bDrawn ? 1 : 0;
        }
        else
        {
            Decal(Parts[Paint],-1.98,1.98,0.36,0.71,-0.016);
            Decal(Parts[Concrete],-1.73,-1.46,0.42,0.65,-0.022);
            Decal(Parts[Concrete],-1.29,-1.02,0.42,0.65,-0.022);
            Decal(Parts[Concrete],-0.64,1.65,0.49,0.57,-0.022);
        }
        ++Stats.Signs;
        if(bPerimeter && Wall.bKeepLegacyBoards) { ++Stats.MountedPanels; }
    }
}
