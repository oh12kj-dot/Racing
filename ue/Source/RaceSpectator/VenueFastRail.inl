// Two stamped rails. X is depth behind the original collision face (m);
// Y is height within one stamped beam (m). The front edge never crosses
// the contact plane. Rounded front ridges are authored as short facets.
const FVector2D FastRailProfile[] = {
    {0.142,0.000},{0.093,0.024},{0.033,0.069},{0.030,0.097},
    {0.070,0.132},{0.114,0.157},{0.070,0.182},{0.030,0.217},
    {0.033,0.245},{0.093,0.292},{0.142,0.316},
};
constexpr double FastRailLift[] = {0.22,0.79};
constexpr double FastRailShell=0.013;

FVector FastRailVertex(const FVenueWallPoint& P,int32 I,double Z,bool bBack)
{
    const FVector2D Profile=FastRailProfile[I];
    return UePos(P.Bottom)+FVector::UpVector*(100.0*(Z+Profile.Y))
        -WallIn(P)*(100.0*(Profile.X+(bBack ? FastRailShell : 0.0)));
}

void DressFastRailSpan(const FVenueWallPoint& A,const FVenueWallPoint& B,FStrip (&Parts)[BarrierPartCount])
{
    const FVector Up=FVector::UpVector;
    for (const double Z : FastRailLift)
    {
        constexpr int32 Last=UE_ARRAY_COUNT(FastRailProfile)-1;
        for (int32 I=1; I<=Last; ++I)
        {
            const FVector2D D=FastRailProfile[I]-FastRailProfile[I-1];
            const FVector N0=(WallIn(A)*D.Y+Up*D.X).GetSafeNormal();
            const FVector N1=(WallIn(B)*D.Y+Up*D.X).GetSafeNormal();
            FStrip& Face=Parts[D.X>0.021 ? RailShade : RailFace];
            Face.AddQuad(FastRailVertex(A,I-1,Z,false),FastRailVertex(A,I,Z,false),
                         FastRailVertex(B,I-1,Z,false),FastRailVertex(B,I,Z,false),N0,N1);
            Parts[RailShade].AddQuad(FastRailVertex(A,I-1,Z,true),FastRailVertex(A,I,Z,true),
                                    FastRailVertex(B,I-1,Z,true),FastRailVertex(B,I,Z,true),-N0,-N1);
        }
        for (const int32 I : {0,Last})
            DressQuad(Parts[RailFace],FastRailVertex(A,I,Z,false),FastRailVertex(A,I,Z,true),
                FastRailVertex(B,I,Z,false),FastRailVertex(B,I,Z,true),I==Last ? Up : -Up);
    }
}

void FastRailDecal(const FVenueWallPoint& A,const FVenueWallPoint& B,FStrip& Part,double Z0,double Z1,double Depth)
{
    const FVector Up=FVector::UpVector;
    const FVector L=WallPt(A,0.0,Depth), R=WallPt(B,0.0,Depth);
    Part.AddQuad(L+Up*(100.0*Z0),L+Up*(100.0*Z1),R+Up*(100.0*Z0),R+Up*(100.0*Z1),WallIn(A),WallIn(B));
}

void DressFastRail(const FVenueWall& Wall,FStrip (&Parts)[BarrierPartCount],FBarrierDressStats& Stats)
{
    ++Stats.FastRail;
    const FVector Up=FVector::UpVector;
    const FVenueWallPoint& Head=Wall.Points[0];
    const FVenueWallPoint& Tail=Wall.Points.Last();
    for (int32 I=1; I<Wall.Points.Num(); ++I)
        DressFastRailSpan(Wall.Points[I-1],Wall.Points[I],Parts);

    // Bracketed post centres run with the authored station table. The foot
    // is long enough to reach the sculpted ground behind the run-off.
    const auto Post=[&](const FVenueWallPoint& P,bool bTerminal)
    {
        const FVector In=WallIn(P), Along=FVector::CrossProduct(Up,In);
        const FVector Base=WallPt(P,0.0,0.33);
        DressBeam(Parts[RailShade],Base-Up*115.0,Base+Up*(bTerminal ? 113.0 : 110.0),Along,
                  bTerminal ? 8.0 : 5.1,bTerminal ? 8.0 : 6.0);
        for (const double Z : FastRailLift)
        {
            const FVector M=UePos(P.Bottom)+Up*(100.0*(Z+0.156));
            DressBeam(Parts[RailShade],M-In*12.0,M-In*34.0,Along,bTerminal ? 7.0 : 4.3,6.0);
        }
        ++Stats.RailPosts;
    };
    for (double S=Head.S+2.1; S<Tail.S-1.7; S+=2.1)
        Post(WallSample(Wall,S),false);

    // Row joints alternate along S. Use narrow overlapping plates and bolt
    // heads on the outward face of the crest rather than a flat billboard.
    for (int32 Row=0; Row<UE_ARRAY_COUNT(FastRailLift); ++Row)
        for (double S=Head.S+4.0+2.1*Row; S<Tail.S-0.8; S+=4.2)
        {
            const double Z=FastRailLift[Row]+0.074;
            const auto A=WallSample(Wall,S-0.13),B=WallSample(Wall,S+0.13);
            FastRailDecal(A,B,Parts[RailShade],Z,Z+0.018,0.025);
            for (const double Side : {-0.075,0.075})
                FastRailDecal(WallSample(Wall,S+Side-0.016),WallSample(Wall,S+Side+0.016),
                    Parts[RailFace],Z+0.004,Z+0.014,0.021);
            ++Stats.RailJoints;
        }
    for (double S=Head.S+13.5; S<Tail.S-1.5; S+=18.0)
    {
        const auto A=WallSample(Wall,S-0.081), B=WallSample(Wall,S+0.081);
        FastRailDecal(A,B,Parts[Mount],0.851,0.895,0.022);
        FastRailDecal(WallSample(Wall,S-0.055),WallSample(Wall,S+0.055),
            Parts[RailReflect],0.859,0.886,0.018);
        ++Stats.RailMarkers;
    }

    // Capped ends connect into the previous and next perimeter sections.
    for (bool bFirst : {true,false})
    {
        const FVenueWallPoint& P=bFirst ? Head : Tail;
        const double S=P.S+(bFirst ? 0.13 : -0.13);
        Post(WallSample(Wall,S),true);
        const FVector EndNormal=FVector::CrossProduct(Up,WallIn(P))*(bFirst ? 1.0 : -1.0);
        for (const double Z : FastRailLift)
            for (int32 I=1; I<UE_ARRAY_COUNT(FastRailProfile); ++I)
                DressQuad(Parts[RailShade],FastRailVertex(P,I-1,Z,false),FastRailVertex(P,I,Z,false),
                    FastRailVertex(P,I-1,Z,true),FastRailVertex(P,I,Z,true),EndNormal);
        const FVenueWallPoint Q=WallSample(Wall,P.S+(bFirst ? 0.29 : -0.29));
        const FVenueWallPoint A=bFirst ? P : Q, B=bFirst ? Q : P;
        FastRailDecal(A,B,Parts[RailShade],0.24,1.10,0.017);
        FastRailDecal(A,B,Parts[RailReflect],0.91,0.97,0.014);
        ++Stats.RailEnds;
    }
}
