// Spectators away from the main grandstands (venue-liveliness stage 1, 2026-12-21). Included inside
// VenueFacilities.cpp's anonymous namespace. Presentation only: no collision, nothing reaches the simulator.
// Their motion is the grandstand crowd's: a pure function of the recording and the picture time
// (UVenueCrowdAnimation), so pause, seek and replay show the same people in the same pose.

struct FCrowdOut
{
    FBatch* Batch;                                  // [Finishes], animated sections
    TArray<UVenueCrowdAnimation::FMotion>* Motions; // [Finishes]
    TArray<UVenueCrowdAnimation::FPerson>* People;
};

double CrowdUnit(uint32 N)
{
    N=(N^(N>>16u))*0x7feb352du;
    N=(N^(N>>15u))*0x846ca68bu;
    return double((N^(N>>16u))&0xffffu)/65535.0;
}

// The grandstand's seated spectator, for other seats: hip at (SX, HipY, H+0.22) in fixture space, facing +Y.
// Same body, colours and reaction parameters as the main stands.
void AddSeatedPerson(FCrowdOut& Out,const FFixture& F,double SX,double HipY,double H,uint32 Pattern)
{
    const double SZ=0.55+0.15*((Pattern>>12u)&7u)/7.0;
    const int32 Shirts[]={CrowdDark,CrowdLight,Orange,Cream,Blue,Trim};
    const int32 Shirt=Shirts[(Pattern>>16u)%UE_ARRAY_COUNT(Shirts)];
    const float Phase=static_cast<float>(Pattern%10000u)*0.0006283185f;
    const FVector Hip=F.Point(SX,HipY,H+0.22);
    const uint32 Mood=(Pattern*2654435761u)^(Pattern>>13u);
    const FVector Neck=F.Point(SX,HipY+0.03,H+SZ);
    const int32 Person=Out.People->Add({Hip,F.Along,F.Across,
        static_cast<uint8>((Mood>>4u)%FVenueCrowdStimulus::Buckets),
        0.6f+0.4f*((Mood>>8u)&255u)/255.f, 0.35f+0.45f*((Mood>>16u)&255u)/255.f,
        (Mood>>24u)%100u<65u});
    int8 Part=0;
    auto PersonPart=[&](int32 Material,int8 Arm,const FVector& Shoulder,auto&& Make)
    {
        const int32 Start=Out.Batch[Material].Vertices.Num();
        Make(Out.Batch[Material]);
        const UVenueCrowdAnimation::FMotion Motion{Hip,Shoulder,F.Along,F.Across,Phase,Arm,Neck,Person,Part};
        for (int32 V=Start; V<Out.Batch[Material].Vertices.Num(); ++V) Out.Motions[Material].Add(Motion);
    };
    PersonPart(Shirt,0,Hip,[&](FBatch& B){
        F.Taper(B,SX,HipY,H+0.22,H+SZ,0.13,0.12,0.19,0.11,6); });
    Part=1;
    PersonPart(Skin,0,Hip,[&](FBatch& B){
        F.Taper(B,SX,HipY+0.03,H+SZ,H+SZ+0.09,0.055,0.055,0.11,0.11,6,true,false);
        F.Taper(B,SX,HipY+0.03,H+SZ+0.09,H+SZ+0.21,0.11,0.11,0.06,0.06,6,false,true); });
    Part=0;
    for (int8 Side : {int8(-1),int8(1)})
    {
        const double AX=SX+Side*0.215;
        const FVector Shoulder=F.Point(AX,HipY,H+SZ-0.07);
        PersonPart(Shirt,Side,Shoulder,[&](FBatch& B){
            F.Taper(B,AX,HipY-0.005,H+SZ-0.28,H+SZ-0.04,0.038,0.06,0.058,0.085,4); });
        PersonPart(Skin,Side,Shoulder,[&](FBatch& B){
            F.Taper(B,AX,HipY-0.005,H+SZ-0.35,H+SZ-0.27,0.025,0.04,0.038,0.055,4); });
    }
}

// A standing spectator seen from the far side of the track: legs (static), a four-sided torso and head
// (animated, the head turns with passing cars). About a fifth of the grandstand body's vertices, so a
// fence line of them costs little to pose. F.Origin is at the feet; F.Across faces the track.
void AddStandingPerson(FCrowdOut& Out,FBatch* Static,const FFixture& F,uint32 Pattern)
{
    const double K=0.92+0.14*CrowdUnit(Pattern+3);
    const int32 Legs[]={CrowdDark,CrowdDark,CrowdLight,CrowdDark};
    const int32 Shirts[]={CrowdDark,CrowdLight,Orange,Cream,Blue,Trim,WhiteClad,Stripe,Orange,Blue};
    const int32 Shirt=Shirts[static_cast<int32>(CrowdUnit(Pattern+5)*UE_ARRAY_COUNT(Shirts)*0.9999)];
    F.Taper(Static[Legs[static_cast<int32>(CrowdUnit(Pattern+7)*3.9999)]],0.0,0.0,0.0,0.86*K,0.13,0.09,0.15,0.10,4,false,false);
    const float Phase=static_cast<float>(CrowdUnit(Pattern+11)*6.2831853);
    const FVector Hip=F.Point(0.0,0.0,0.86*K), Neck=F.Point(0.0,0.01,1.42*K);
    const uint32 Mood=(Pattern*2654435761u)^(Pattern>>13u);
    // Standing people do not cheer: the seated rise would lift the torso off the legs.
    const int32 Person=Out.People->Add({Hip,F.Along,F.Across,
        static_cast<uint8>((Mood>>4u)%FVenueCrowdStimulus::Buckets),
        0.5f+0.5f*((Mood>>8u)&255u)/255.f, 0.7f, false});
    auto PersonPart=[&](int32 Material,int8 Part,auto&& Make)
    {
        const int32 Start=Out.Batch[Material].Vertices.Num();
        Make(Out.Batch[Material]);
        const UVenueCrowdAnimation::FMotion Motion{Hip,Hip,F.Along,F.Across,Phase,int8(0),Neck,Person,Part};
        for (int32 V=Start; V<Out.Batch[Material].Vertices.Num(); ++V) Out.Motions[Material].Add(Motion);
    };
    PersonPart(Shirt,0,[&](FBatch& B){ F.Taper(B,0.0,0.0,0.84*K,1.42*K,0.15,0.10,0.20,0.11,4,false,true); });
    PersonPart(Skin,1,[&](FBatch& B){ F.Taper(B,0.0,0.01,1.42*K,1.63*K,0.085,0.085,0.07,0.07,4,false,true); });
}

// Bottom (UE cm) and unit inward normal (towards the track) of a venue wall at arc length S.
bool CrowdWallFoot(const FVenueWall& Wall,double S,FVector& Bottom,FVector& In)
{
    if (Wall.Points.Num()<2 || S<Wall.Points[0].S || S>Wall.Points.Last().S) { return false; }
    int32 Lo=0, Hi=Wall.Points.Num()-1;
    while (Hi-Lo>1)
    {
        const int32 M=(Lo+Hi)/2;
        if (Wall.Points[M].S<=S) { Lo=M; } else { Hi=M; }
    }
    const FVenueWallPoint& A=Wall.Points[Lo];
    const FVenueWallPoint& B=Wall.Points[Hi];
    const double U=B.S>A.S ? FMath::Clamp((S-A.S)/(B.S-A.S),0.0,1.0) : 0.0;
    const FVector3d Foot=FMath::Lerp(A.Bottom,B.Bottom,U), Inward=FMath::Lerp(A.Inward,B.Inward,U);
    Bottom=FVector(Foot.X,Foot.Z,Foot.Y)*100.0;
    In=FVector(Inward.X,Inward.Z,Inward.Y).GetSafeNormal2D();
    return !In.IsNearlyZero();
}

struct FCrowdSet
{
    FBatch Batch[Finishes];
    TArray<UVenueCrowdAnimation::FMotion> Motions[Finishes];
    TArray<UVenueCrowdAnimation::FPerson> People;
    bool bShadow=false;
};

// Splits the stand, terrace and bank crowd by where each person is, so that each cell is culled and posed
// on its own. Vertices, triangles and motions are copied unchanged; only the person index is renumbered.
void SplitCrowd(const FBatch* Batch,const TArray<UVenueCrowdAnimation::FMotion>* Motions,
    const TArray<UVenueCrowdAnimation::FPerson>& People,double CellCm,TArray<FCrowdSet>& Sets)
{
    TMap<FIntPoint,int32> Cells;
    TArray<int32> SetOf, IndexOf;
    for (const UVenueCrowdAnimation::FPerson& Person : People)
    {
        const FIntPoint Cell=CellCm>0.0
            ? FIntPoint(FMath::FloorToInt(Person.Hip.X/CellCm),FMath::FloorToInt(Person.Hip.Y/CellCm)) : FIntPoint(0,0);
        int32* Set=Cells.Find(Cell);
        if (!Set) { Set=&Cells.Add(Cell,Sets.AddDefaulted()); Sets[*Set].bShadow=true; }
        SetOf.Add(*Set);
        IndexOf.Add(Sets[*Set].People.Add(Person));
    }
    for (int32 I=0; I<Finishes; ++I)
    {
        const FBatch& From=Batch[I];
        TArray<int32> Vertex;
        Vertex.Init(INDEX_NONE,From.Vertices.Num());
        for (int32 V=0; V<From.Vertices.Num(); ++V)
        {
            UVenueCrowdAnimation::FMotion Motion=Motions[I][V];
            FCrowdSet& Set=Sets[SetOf[Motion.Person]];
            Motion.Person=IndexOf[Motion.Person];
            Vertex[V]=Set.Batch[I].Vertices.Add(From.Vertices[V]);
            Set.Batch[I].Normals.Add(From.Normals[V]);
            Set.Motions[I].Add(Motion);
        }
        for (const int32 V : From.Indices)
            Sets[SetOf[Motions[I][V].Person]].Batch[I].Indices.Add(Vertex[V]);
    }
}

struct FTracksideCrowdStats { int32 Zones=0, Standing=0, Seated=0, SkippedGround=0; };

// Standing spectators along the CrowdZones of VenueTracksideSites.h, in clusters of varying density,
// up to three deep. One set per zone, so each zone is culled and posed on its own.
void BuildTracksideCrowd(const FTrackGeometry& Track,const FVenueScene& Scene,FBatch* Static,
    TArray<FCrowdSet>& Sets,FTracksideCrowdStats& Stats)
{
    using namespace VenueTrackside;
    for (int32 Z=0; Z<UE_ARRAY_COUNT(CrowdZones); ++Z)
    {
        const FCrowdZone& Zone=CrowdZones[Z];
        const FVenueWall* Wall=Track.VenueWalls.FindByPredicate([&](const FVenueWall& W) { return W.Id==Zone.Wall; });
        if (!Wall) { continue; }
        FCrowdSet& Set=Sets.AddDefaulted_GetRef();
        FCrowdOut Out{Set.Batch,Set.Motions,&Set.People};
        ++Stats.Zones;
        int32 Step=0;
        for (double S=Zone.From; S<Zone.To; S+=0.9, ++Step)
        {
            if (NearRig(S,Wall->bLeft,CrowdRigWindow) || SightCleared(S,Wall->bLeft,true)
                || NearFlagPost(S,Wall->bLeft,CrowdPostWindow)) { continue; }
            // Clusters: groups along the fence with gaps between them, densest near the middle of a group.
            const double Cluster=0.42+0.30*FMath::Sin(S*0.041+Z*1.7)+0.22*FMath::Sin(S*0.13+Z*0.6);
            for (int32 Row=0; Row<3; ++Row)
            {
                const uint32 Key=static_cast<uint32>(Z*1000003+Step*131+Row*17)+77u;
                if (CrowdUnit(Key)>=Cluster-0.28*Row) { continue; }
                const double Depth=FMath::Min(CrowdDepthMax,CrowdDepthMin+0.85*Row+0.35*CrowdUnit(Key+1));
                const double SAt=FMath::Clamp(S+0.30*(CrowdUnit(Key+2)-0.5),Zone.From,Zone.To);
                FVector Foot, In;
                if (!CrowdWallFoot(*Wall,SAt,Foot,In)) { continue; }
                FVector P=Foot-In*(100.0*Depth);
                const double Ground=Scene.Height(P.X,P.Y);
                // Stand only where the visual terrain meets the wall foot (no floating or buried people).
                if (!FMath::IsFinite(Ground) || Ground>Foot.Z+80.0 || Ground<Foot.Z-250.0) { ++Stats.SkippedGround; continue; }
                P.Z=Ground;
                const double Yaw=0.5*(CrowdUnit(Key+4)-0.5);
                const FVector Along=FVector::CrossProduct(FVector::UpVector,In).GetSafeNormal();
                const FVector Facing=(FMath::Cos(Yaw)*In+FMath::Sin(Yaw)*Along).GetSafeNormal();
                const FFixture F{P,FVector::CrossProduct(FVector::UpVector,Facing).GetSafeNormal(),Facing};
                AddStandingPerson(Out,Static,F,Key*2654435761u);
                ++Stats.Standing;
            }
        }
    }
}
