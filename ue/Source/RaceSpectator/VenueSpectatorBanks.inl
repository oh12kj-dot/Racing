// Grass spectator banks (VenueSpectatorBanks.h, docs/spectator-banks.md), included in VenueFacilities.cpp's
// anonymous namespace. Presentation only: the berm is a turf mesh over the unchanged visual terrain, the
// spectators join the animated crowd of the main stands, and the dressing goes into the opaque facility
// batches. No collider, no track or simulator input.

// The berm's own turf, drawn with the terrain's ground material so the two read as one field.
struct FBankTurf
{
    TArray<FVector> V, Normal;
    TArray<int32> Tri;
    TArray<FVector2D> UV;
    TArray<FLinearColor> Color;
};

struct FBankStats { int32 Banks=0, People=0, Standing=0, Sitting=0, Still=0, Tents=0, Flags=0, Sheets=0, TurfTriangles=0; };

double BankUnit(uint32 N)
{
    N ^= N >> 16; N *= 0x7feb352du; N ^= N >> 15; N *= 0x846ca68bu; N ^= N >> 16;
    return static_cast<double>(N & 0xffffu) / 65535.0;
}

// The turf sits this far above the terrain where the berm meets it, so the two never fight.
constexpr double BankLiftCm = 4.0;

// A point on the bank (UE cm): arc length S, distance D from the centre line on the bank's side.
FVector BankPoint(const FTrackGeometry& Track,const FVenueScene& Scene,const VenueSpectatorBanks::FBank& Bank,double S,double D)
{
    FVector P=Track.ToUe(S,Bank.bLeft ? D : -D);
    P.Z=Scene.Height(P.X,P.Y)+BankLiftCm+100.0*VenueSpectatorBanks::Rise(Bank,S,D);
    return P;
}

// Fixture standing on the bank at (S, D): +Y faces the road, +X runs with the direction of travel on the
// right-hand side (the axes of At()); a left-hand bank turns both so +Y still faces the road.
FFixture BankFixture(const FTrackGeometry& Track,const FVenueScene& Scene,const VenueSpectatorBanks::FBank& Bank,double S,double D)
{
    FFixture F=At(Track,S,Bank.bLeft ? D : -D);
    if (Bank.bLeft) { F.Along=-F.Along; F.Across=-F.Across; }
    F.Origin=BankPoint(Track,Scene,Bank,S,D);
    return F;
}

// Arc length along the crest. Around the hairpin one metre of road is three metres of bank, so the bank is
// laid out in metres along its crest, not in metres of road.
struct FBankArc
{
    static constexpr double Step=0.5;
    TArray<double> S; // road arc length at every Step metres along the crest, From-1 .. To+1
    double Length() const { return (S.Num()-1)*Step; }
    double SAt(double A) const
    {
        const double U=FMath::Clamp(A/Step,0.0,double(S.Num()-1));
        const int32 I=FMath::Min(FMath::FloorToInt(U),S.Num()-2);
        return FMath::Lerp(S[I],S[I+1],U-I);
    }
    double AAt(double Road) const
    {
        int32 I=0;
        while (I+2<S.Num() && S[I+1]<Road) { ++I; }
        const double Span=S[I+1]-S[I];
        return (I+(Span>0.0 ? FMath::Clamp((Road-S[I])/Span,0.0,1.0) : 0.0))*Step;
    }
};

FBankArc MakeBankArc(const FTrackGeometry& Track,const VenueSpectatorBanks::FBank& Bank)
{
    FBankArc Arc;
    const double T=Bank.bLeft ? Bank.Crest : -Bank.Crest;
    double Road=Bank.From-1.0;
    Arc.S.Add(Road);
    while (Road<Bank.To+1.0 && Arc.S.Num()<100000)
    {
        const double Stretch=FVector::Dist(Track.ToUe(Road+0.25,T),Track.ToUe(Road-0.25,T))/50.0;
        Road=FMath::Min(Road+FBankArc::Step/FMath::Max(Stretch,0.2),Bank.To+1.0);
        Arc.S.Add(Road);
    }
    return Arc;
}

void BuildBankTurf(const FTrackGeometry& Track,const FVenueScene& Scene,const VenueSpectatorBanks::FBank& Bank,
    const FBankArc& Arc,FBankTurf& Turf,FBankStats& Stats)
{
    constexpr double StepA=2.0, StepD=1.0;
    const int32 NS=FMath::CeilToInt(Arc.Length()/StepA)+1;
    const int32 ND=FMath::CeilToInt((Bank.Back-Bank.Toe+2.0)/StepD)+1;
    const int32 First=Turf.V.Num();
    for (int32 I=0; I<NS; ++I)
        for (int32 J=0; J<ND; ++J)
        {
            const double S=Arc.SAt(FMath::Min(I*StepA,Arc.Length()));
            const double D=FMath::Min(Bank.Toe-1.0+J*StepD,Bank.Back+1.0);
            const FVector P=BankPoint(Track,Scene,Bank,S,D);
            Turf.V.Add(P);
            Turf.UV.Add(FVector2D(P.X,P.Y)*.01);
            // Mown verge like the terrain near the road, a little worn and dry on the crest where people stand.
            const uint32 Key=uint32(FMath::RoundToInt(S*7.0))*2654435761u ^ uint32(FMath::RoundToInt(D*13.0))*40503u;
            const double Wear=FMath::Clamp(1.0-FMath::Abs(D-Bank.Crest)/(0.5*(Bank.Back-Bank.Toe)),0.0,1.0)
                *(VenueSpectatorBanks::Rise(Bank,S,D)>0.2 ? 1.0 : 0.0);
            const FLinearColor Mown=FMath::Lerp(FLinearColor(.058f,.093f,.026f),FLinearColor(.083f,.106f,.036f),float(BankUnit(Key)));
            Turf.Color.Add(CourseLook::Turf(FMath::Lerp(Mown,FLinearColor(.118f,.103f,.050f),float(.28*Wear*BankUnit(Key+77u)))));
        }
    auto Idx=[&](int32 I,int32 J) { return First+I*ND+J; };
    for (int32 I=0; I<NS; ++I)
        for (int32 J=0; J<ND; ++J)
        {
            const FVector A=Turf.V[Idx(FMath::Min(I+1,NS-1),J)]-Turf.V[Idx(FMath::Max(I-1,0),J)];
            const FVector B=Turf.V[Idx(I,FMath::Min(J+1,ND-1))]-Turf.V[Idx(I,FMath::Max(J-1,0))];
            FVector N=FVector::CrossProduct(A,B).GetSafeNormal();
            if (N.Z<0.0) { N=-N; }
            Turf.Normal.Add(N.IsNearlyZero() ? FVector::UpVector : N);
        }
    // The terrain's triangles face up with a negative winding cross product (VenueScene.cpp); match it.
    auto Tri=[&](int32 A,int32 B,int32 C)
    {
        if (FVector::CrossProduct(Turf.V[B]-Turf.V[A],Turf.V[C]-Turf.V[A]).Z>0.0) { Swap(B,C); }
        Turf.Tri.Append({A,B,C});
        ++Stats.TurfTriangles;
    };
    for (int32 I=0; I+1<NS; ++I)
        for (int32 J=0; J+1<ND; ++J)
        {
            Tri(Idx(I,J),Idx(I+1,J+1),Idx(I+1,J));
            Tri(Idx(I,J),Idx(I,J+1),Idx(I+1,J+1));
        }
}

// One spectator. Standing people turn about their feet; sitting people sit on the grass, legs toward the
// road. The parts use the crowd animation's conventions: Part 0 moves with the body, Part 1 is the head
// (turning about Neck), Arm -1/+1 swings about the shoulder and goes up when the person cheers.
void AddBankSpectator(const FFixture& F,bool bSitting,uint32 Key,FBatch* CrowdBatch,
    TArray<UVenueCrowdAnimation::FMotion>* CrowdMotions,TArray<UVenueCrowdAnimation::FPerson>& CrowdPeople)
{
    const int32 Shirts[]={CrowdDark,CrowdLight,Orange,Cream,Blue,Trim,WhiteClad,CrowdLight};
    const int32 Legs[]={CrowdDark,Blue,Interior,Steel,CrowdDark};
    const int32 Shirt=Shirts[(Key>>3)%UE_ARRAY_COUNT(Shirts)];
    const int32 Leg=Legs[(Key>>9)%UE_ARRAY_COUNT(Legs)];
    const double Size=0.93+0.14*BankUnit(Key+5u);
    const double Seat=bSitting ? 0.13 : 0.0;
    const double Waist=bSitting ? 0.16 : 0.84*Size;
    const double Neck=bSitting ? 0.70*Size : 1.44*Size;
    const FVector Pivot=F.Point(0.0,0.0,Seat);
    const FVector NeckPoint=F.Point(0.0,0.0,Neck);
    const uint32 Mood=(Key*2654435761u)^(Key>>13u);
    const int32 Person=CrowdPeople.Add({F.Point(0.0,0.0,Waist),F.Along,F.Across,
        static_cast<uint8>((Mood>>4u)%FVenueCrowdStimulus::Buckets),
        0.55f+0.45f*((Mood>>8u)&255u)/255.f, 0.30f+0.45f*((Mood>>16u)&255u)/255.f,
        (Mood>>24u)%100u<70u, 0.0f});
    const float Phase=static_cast<float>(Key%10000u)*0.0006283185f;
    int8 Part=0;
    auto PersonPart=[&](int32 Material,int8 Arm,const FVector& Shoulder,auto&& Build)
    {
        const int32 Start=CrowdBatch[Material].Vertices.Num();
        Build(CrowdBatch[Material]);
        const UVenueCrowdAnimation::FMotion Motion{Pivot,Shoulder,F.Along,F.Across,Phase,Arm,NeckPoint,Person,Part};
        for (int32 V=Start; V<CrowdBatch[Material].Vertices.Num(); ++V) CrowdMotions[Material].Add(Motion);
    };
    if (bSitting)
    {
        // Legs stretched out toward the road, knees a little up.
        PersonPart(Leg,0,Pivot,[&](FBatch& B){ F.Box(B,-0.15,0.15,0.0,0.52*Size,0.0,0.17); });
        PersonPart(Shirt,0,Pivot,[&](FBatch& B){
            F.Taper(B,0.0,-0.03,Waist-0.04,Neck,0.14,0.11,0.19,0.11,6); });
    }
    else
    {
        PersonPart(Leg,0,Pivot,[&](FBatch& B){
            F.Taper(B,0.0,0.0,0.0,Waist,0.13,0.08,0.15,0.10,4); });
        PersonPart(Shirt,0,Pivot,[&](FBatch& B){
            F.Taper(B,0.0,0.0,Waist,Neck,0.15,0.11,0.20,0.115,6); });
    }
    Part=1;
    const double Y=bSitting ? -0.03 : 0.0;
    PersonPart(Skin,0,Pivot,[&](FBatch& B){
        F.Taper(B,0.0,Y,Neck,Neck+0.22*Size,0.10,0.10,0.085,0.085,6,false,true); });
    if ((Key>>17)%4u==0u)
    {
        // A cap in a team colour.
        const int32 Caps[]={Orange,Blue,WhiteClad,Trim};
        PersonPart(Caps[(Key>>20)%4u],0,Pivot,[&](FBatch& B){
            F.Taper(B,0.0,Y+0.03,Neck+0.20*Size,Neck+0.255*Size,0.11,0.13,0.10,0.10,4); });
    }
    Part=0;
    for (int8 Side : {int8(-1),int8(1)})
    {
        const double AX=Side*0.215*Size;
        const FVector Shoulder=F.Point(AX,Y,Neck-0.07);
        PersonPart(Shirt,Side,Shoulder,[&](FBatch& B){
            F.Taper(B,AX,Y-0.005,Neck-0.62*Size,Neck-0.04,0.035,0.045,0.055,0.075,4); });
    }
}

// A still spectator for the back of a group: three boxes, no animation. At broadcast distance it reads as
// part of the crowd and costs nothing per frame.
void AddBankFiller(const FFixture& F,uint32 Key,FBatch* Batch)
{
    const int32 Shirts[]={CrowdDark,CrowdLight,Orange,Cream,Blue,Trim,WhiteClad,CrowdLight};
    const int32 Legs[]={CrowdDark,Blue,Interior,Steel,CrowdDark};
    const double Size=0.93+0.14*BankUnit(Key+5u);
    if (BankUnit(Key+7u)<0.35)
    {
        F.Box(Batch[Legs[(Key>>9)%UE_ARRAY_COUNT(Legs)]],-0.15,0.15,-0.05,0.48*Size,0.0,0.17);
        F.Box(Batch[Shirts[(Key>>3)%UE_ARRAY_COUNT(Shirts)]],-0.18,0.18,-0.14,0.06,0.10,0.70*Size);
        F.Box(Batch[Skin],-0.09,0.09,-0.13,0.05,0.70*Size,0.90*Size);
    }
    else
    {
        F.Box(Batch[Legs[(Key>>9)%UE_ARRAY_COUNT(Legs)]],-0.14,0.14,-0.08,0.08,0.0,0.84*Size);
        F.Box(Batch[Shirts[(Key>>3)%UE_ARRAY_COUNT(Shirts)]],-0.20,0.20,-0.11,0.11,0.84*Size,1.44*Size);
        F.Box(Batch[Skin],-0.09,0.09,-0.10,0.09,1.44*Size,1.66*Size);
    }
}

// A pop-up tent: four legs on the ground, a flat roof with a valance and a low peak.
void AddBankTent(const FTrackGeometry& Track,FVenueScene& Scene,const VenueSpectatorBanks::FBank& Bank,
    double S,double SPerMetre,double D,int32 Colour,FBatch* Batch)
{
    constexpr double Half=1.5;
    // Feet in metres along and across the bank; in the fixture +X runs with S on a right-hand bank (against
    // it on a left-hand one) and +Y points to the road, so a foot nearer the road (smaller D) has a larger Y.
    struct FFoot { double X, Y; FVector Ground; };
    FFoot Feet[4];
    double Top=-TNumericLimits<double>::Max();
    int32 K=0;
    for (const double DS : {-Half,Half})
        for (const double DD : {-Half,Half})
        {
            Feet[K]={(Bank.bLeft ? -DS : DS)*0.97,-DD*0.97,BankPoint(Track,Scene,Bank,S+DS*SPerMetre,D+DD)};
            Top=FMath::Max(Top,Feet[K].Ground.Z);
            ++K;
        }
    FFixture F=BankFixture(Track,Scene,Bank,S,D);
    F.Origin.Z=Top;
    const double Roof=2.15;
    for (const FFoot& Foot : Feet)
    {
        // Each leg reaches down to its own ground point.
        F.Box(Batch[Steel],Foot.X-.025,Foot.X+.025,Foot.Y-.025,Foot.Y+.025,(Foot.Ground.Z-Top)/100.0,Roof);
    }
    F.Box(Batch[Colour],-Half,Half,-Half,Half,Roof,Roof+.05);
    for (const double Y : {-Half,Half})
        F.Box(Batch[Colour],-Half,Half,Y-.012,Y+.012,Roof-.24,Roof);
    for (const double X : {-Half,Half})
        F.Box(Batch[Colour],X-.012,X+.012,-Half,Half,Roof-.24,Roof);
    // Low pyramid peak: four sloping triangles (a quad with a repeated corner).
    const FVector Apex=F.Point(0.0,0.0,Roof+.55);
    const FVector C0=F.Point(-Half,-Half,Roof+.05), C1=F.Point(Half,-Half,Roof+.05), C2=F.Point(Half,Half,Roof+.05), C3=F.Point(-Half,Half,Roof+.05);
    Batch[Colour].Quad(C0,C1,Apex,Apex);
    Batch[Colour].Quad(C1,C2,Apex,Apex);
    Batch[Colour].Quad(C2,C3,Apex,Apex);
    Batch[Colour].Quad(C3,C0,Apex,Apex);
    Scene.AddSightBarrier(F.Point(-Half,Half,Roof+.55),F.Point(Half,Half,Roof+.55));
}

FBankStats BuildSpectatorBanks(const FTrackGeometry& Track,FVenueScene& Scene,FBatch* Batch,FBatch* CrowdBatch,
    TArray<UVenueCrowdAnimation::FMotion>* CrowdMotions,TArray<UVenueCrowdAnimation::FPerson>& CrowdPeople,FBankTurf& Turf)
{
    FBankStats Stats;
    for (int32 BankIndex=0; BankIndex<UE_ARRAY_COUNT(VenueSpectatorBanks::Banks); ++BankIndex)
    {
        const VenueSpectatorBanks::FBank& Bank=VenueSpectatorBanks::Banks[BankIndex];
        // Refuse a bank whose terrain is not there rather than leaving a floating berm.
        bool bTerrain=true;
        for (const double S : {Bank.From,0.5*(Bank.From+Bank.To),Bank.To})
            for (const double D : {Bank.Toe,Bank.Back})
            {
                const FVector P=Track.ToUe(S,Bank.bLeft ? D : -D);
                const double H=Scene.Height(P.X,P.Y);
                bTerrain&=FMath::IsFinite(H) && H>-1.0e8;
            }
        if (!bTerrain) { continue; }
        ++Stats.Banks;
        const FBankArc Arc=MakeBankArc(Track,Bank);
        auto SPerMetre=[&](double A) { return Arc.SAt(A+0.5)-Arc.SAt(A-0.5); };
        BuildBankTurf(Track,Scene,Bank,Arc,Turf,Stats);
        const uint32 Seed=0x5bd1e995u*uint32(BankIndex+1);
        constexpr double TentDepth=4.0;

        // Candidate spots on a jittered grid between the toe fence and the tents. Groups come from a slow
        // along-track density, so the bank fills in clusters like a real crowd rather than an even carpet.
        struct FSpot { double S, A, D, Score; uint32 Key; };
        TArray<FSpot> Spots;
        const double A0=Arc.AAt(Bank.From+0.6*VenueSpectatorBanks::EndRamp), A1=Arc.AAt(Bank.To-0.6*VenueSpectatorBanks::EndRamp);
        int32 Column=0;
        for (double A=A0; A<=A1; A+=0.95, ++Column)
        {
            const double S=Arc.SAt(A);
            const double Density=0.12+0.88*FMath::Square(0.5+0.5*FMath::Sin(A/23.0+BankIndex*1.7)*FMath::Cos(A/61.0+0.4));
            int32 Row=0;
            for (double D=Bank.Toe+1.4; D<=Bank.Back-TentDepth-0.3; D+=1.3, ++Row)
            {
                const uint32 Key=Seed^(uint32(Column)*73856093u)^(uint32(Row)*19349663u);
                // People line the fence at the front and gather on the crest; the slope between is thinner.
                const double Height=VenueSpectatorBanks::Rise(Bank,S,D)/Bank.Rise;
                const double Front=FMath::Clamp((Bank.Toe+4.0-D)/2.6,0.0,1.0);
                const double Weight=Density*(0.18+0.82*FMath::Max(Front,Height*Height));
                const double Jitter=0.45*(BankUnit(Key+1u)-0.5);
                Spots.Add({Arc.SAt(A+Jitter),A+Jitter,D+0.5*(BankUnit(Key+2u)-0.5),BankUnit(Key)/FMath::Max(Weight,0.05),Key});
            }
        }
        Spots.Sort([](const FSpot& A,const FSpot& B){ return A.Score<B.Score || (A.Score==B.Score && A.Key<B.Key); });
        // The best-placed spots get the animated people, the next ones the still people that fill the groups.
        const int32 Animated=FMath::Min(Spots.Num(),Bank.People);
        for (int32 I=Animated; I<FMath::Min(Spots.Num(),Bank.People+Bank.Fill); ++I)
        {
            FFixture F=BankFixture(Track,Scene,Bank,Spots[I].S,Spots[I].D);
            const double Yaw=0.35*(BankUnit(Spots[I].Key+11u)-0.5);
            const FVector Along=F.Along, Across=F.Across;
            F.Along=Along*FMath::Cos(Yaw)+Across*FMath::Sin(Yaw);
            F.Across=Across*FMath::Cos(Yaw)-Along*FMath::Sin(Yaw);
            AddBankFiller(F,Spots[I].Key,Batch);
            ++Stats.Still;
        }
        Spots.SetNum(Animated);
        // Sitting groups share a picnic sheet: one per 3 m x 2.6 m cell that holds two or more of them.
        TMap<FIntPoint,int32> SheetCells;
        for (const FSpot& Spot : Spots)
        {
            const bool bSitting=BankUnit(Spot.Key+7u)<0.42;
            FFixture F=BankFixture(Track,Scene,Bank,Spot.S,Spot.D);
            // Face the road with a little scatter so the bank is not drilled.
            const double Yaw=0.35*(BankUnit(Spot.Key+11u)-0.5);
            const FVector Along=F.Along, Across=F.Across;
            F.Along=Along*FMath::Cos(Yaw)+Across*FMath::Sin(Yaw);
            F.Across=Across*FMath::Cos(Yaw)-Along*FMath::Sin(Yaw);
            AddBankSpectator(F,bSitting,Spot.Key,CrowdBatch,CrowdMotions,CrowdPeople);
            ++Stats.People;
            if (bSitting)
            {
                ++Stats.Sitting;
                SheetCells.FindOrAdd(FIntPoint(FMath::FloorToInt(Spot.A/3.0),FMath::FloorToInt((Spot.D-Bank.Toe)/2.6)))++;
            }
            else { ++Stats.Standing; }
        }
        const int32 Sheets[]={Orange,Blue,Cream,SeatLight,Trim};
        for (const TPair<FIntPoint,int32>& Cell : SheetCells)
        {
            const uint32 Key=Seed^uint32(Cell.Key.X)*2246822519u^uint32(Cell.Key.Y)*3266489917u;
            if (Cell.Value<2 || BankUnit(Key)>0.7) { continue; }
            const double SA=Arc.SAt(Cell.Key.X*3.0+0.4), SB=Arc.SAt(Cell.Key.X*3.0+2.6);
            const double DA=Bank.Toe+Cell.Key.Y*2.6+0.4, DB=DA+1.8;
            if (SA<Bank.From+2.0 || SB>Bank.To-2.0 || DB>Bank.Back-TentDepth) { continue; }
            auto P=[&](double S,double D) { FVector Q=BankPoint(Track,Scene,Bank,S,D); Q.Z+=1.2; return Q; };
            // The sheet follows the slope at its four corners and faces up.
            FVector A=P(SA,DA), B=P(SB,DA), C=P(SB,DB), D=P(SA,DB);
            if (FVector::CrossProduct(B-A,C-A).Z<0.0) { Swap(B,D); }
            Batch[Sheets[(Key>>5)%UE_ARRAY_COUNT(Sheets)]].Quad(A,B,C,D);
            ++Stats.Sheets;
        }
        // Tents and flags along the back of the bank, clear of the people.
        const int32 TentColours[]={WhiteClad,Orange,Blue,Cream,WhiteClad};
        int32 Slot=0;
        const double TentEnd=Arc.AAt(Bank.To-VenueSpectatorBanks::EndRamp-4.0);
        for (double A=Arc.AAt(Bank.From+VenueSpectatorBanks::EndRamp+4.0); A<=TentEnd; A+=9.5, ++Slot)
        {
            const double S=Arc.SAt(A);
            const uint32 Key=Seed+977u*uint32(Slot);
            const double Pick=BankUnit(Key);
            if (Pick<0.30)
            {
                AddBankTent(Track,Scene,Bank,S,SPerMetre(A),Bank.Back-2.2,TentColours[(Key>>7)%UE_ARRAY_COUNT(TentColours)],Batch);
                ++Stats.Tents;
                A+=1.5;
            }
            else if (Pick<0.46)
            {
                FFixture F=BankFixture(Track,Scene,Bank,S,Bank.Back-1.2);
                const int32 Flags[]={Orange,Blue,Trim,Cream};
                const int32 Colour=Flags[(Key>>9)%UE_ARRAY_COUNT(Flags)];
                F.Box(Batch[Steel],-.03,.03,-.03,.03,-0.05,4.1);
                // The flag flies along the back of the bank, above and behind the people.
                F.Box(Batch[Colour],.03,1.05,-.012,.012,3.35,4.05);
                F.Box(Batch[Stripe],.03,1.05,-.014,.014,3.62,3.70);
                ++Stats.Flags;
            }
        }
        // Low toe fence: posts and two rails just in front of the berm, on the terrain.
        const double FenceFrom=Arc.AAt(Bank.From), FenceTo=Arc.AAt(Bank.To);
        for (double A=FenceFrom; A<=FenceTo; A+=2.4)
        {
            const double D=Bank.Toe-0.6, S=Arc.SAt(A);
            const FFixture F=BankFixture(Track,Scene,Bank,S,D);
            F.Box(Batch[Steel],-.03,.03,-.03,.03,-0.06,1.12);
            const double Next=Arc.SAt(FMath::Min(A+2.4,FenceTo));
            if (Next<=S+0.05) { continue; }
            const FVector Post=BankPoint(Track,Scene,Bank,S,D), NextPost=BankPoint(Track,Scene,Bank,Next,D);
            for (const double Z : {0.55,1.08})
                Beam(Batch[FrameLight],Post+FVector(0,0,Z*100.0),NextPost+FVector(0,0,Z*100.0),.02);
        }
        // Let the director's sight model know where the heads are, along the crest.
        for (double A=FenceFrom; A<FenceTo; A+=10.0)
        {
            const double S=Arc.SAt(A), Next=Arc.SAt(FMath::Min(A+10.0,FenceTo));
            Scene.AddSightBarrier(BankPoint(Track,Scene,Bank,S,Bank.Crest)+FVector(0,0,190.0),
                BankPoint(Track,Scene,Bank,Next,Bank.Crest)+FVector(0,0,190.0));
        }
    }
    return Stats;
}
