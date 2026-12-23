// Visual-only trackside race-day props (camera platforms, marshal props, safety vehicles, trackside tents).
// Included inside VenueFacilities.cpp's anonymous namespace. Presentation only: no collision, no sim impact.

bool TrackClearOfOtherRoad(const FTrackGeometry& Track, double RefS, const FVector& P, double ClearCm)
{
    for (const FTrackStation& St : Track.Stations)
    {
        if (FMath::Abs(Track.Delta(St.S, RefS)) < 75.0) { continue; }
        const FVector C(St.Pos.X * 100.0, St.Pos.Z * 100.0, 0.0);
        if (FVector::Dist2D(C, P) < ClearCm) { return false; }
    }
    return true;
}

int32 BuildCameraPlatforms(const FTrackGeometry& Track, FVenueScene& Scene, FBatch* Batch)
{
    int32 Built = 0;
    for (int32 Index = 0; Index < UE_ARRAY_COUNT(VenueTrackside::Rigs); ++Index)
    {
        const VenueTrackside::FRigSite& Rig = VenueTrackside::Rigs[Index];
        // Skip main straight / pit complex where grandstands and pit roofs already stand.
        if (Rig.S < 350.0 || Rig.S > 3850.0) { continue; }
        const double S = FMath::Fmod(Rig.S + 5.0, Track.Length);
        const FVenueWall* Wall = PostWall(Track, Rig.bLeft, S);
        FVector Bottom, In;
        if (!Wall || !WallAnchor(*Wall, S, Bottom, In)) { continue; }

        const FVector Across = In; // +Y toward track
        const FVector Along = FVector::CrossProduct(In, FVector::UpVector).GetSafeNormal2D();
        FFixture F{Bottom - In * 420.0, Along, Across};

        double Min = TNumericLimits<double>::Max(), Max = -TNumericLimits<double>::Max();
        bool bOk = true;
        for (const double X : {-1.25, 1.25})
        {
            for (const double Y : {-1.25, 1.25})
            {
                const FVector P = F.Point(X, Y, 0.0);
                const double Z = Grade(Scene, F, X, Y);
                if (!FMath::IsFinite(Z) || !TrackClearOfOtherRoad(Track, S, P, 2200.0))
                {
                    bOk = false;
                    break;
                }
                Min = FMath::Min(Min, Z);
                Max = FMath::Max(Max, Z);
            }
            if (!bOk) { break; }
        }
        if (!bOk || Max - Min > 1.8 || Min < -6.0 || Max > 6.0) { continue; }
        F.Origin.Z += 100.0 * (Max + 0.03);

        const double DeckZ = 2.60;
        const double RailZ = 3.58;
        F.Box(Batch[Pad], -1.30, 1.30, -1.30, 1.30, Min - Max - 0.22, 0.04);
        for (const double X : {-1.12, 1.12})
        {
            for (const double Y : {-1.12, 1.12})
            {
                F.Box(Batch[Steel], X - 0.045, X + 0.045, Y - 0.045, Y + 0.045, 0.04, RailZ);
            }
        }
        // Cross braces and steel deck.
        Beam(Batch[Steel], F.Point(-1.12, -1.12, 0.15), F.Point(1.12, -1.12, DeckZ - 0.08), 0.024);
        Beam(Batch[Steel], F.Point(1.12, -1.12, 0.15), F.Point(-1.12, -1.12, DeckZ - 0.08), 0.024);
        F.Box(Batch[RoofMetal], -1.18, 1.18, -1.18, 1.18, DeckZ - 0.08, DeckZ);
        // Perimeter handrails.
        for (const double Z : {DeckZ + 0.50, RailZ})
        {
            F.Box(Batch[FrameLight], -1.16, 1.16, 1.09, 1.15, Z - 0.025, Z + 0.025);
            F.Box(Batch[FrameLight], -1.16, 1.16, -1.15, -1.09, Z - 0.025, Z + 0.025);
            F.Box(Batch[FrameLight], -1.15, -1.09, -1.16, 1.16, Z - 0.025, Z + 0.025);
            F.Box(Batch[FrameLight], 1.09, 1.15, -1.16, 1.16, Z - 0.025, Z + 0.025);
        }
        // Broadcast camera on tripod + camera operator silhouette.
        Beam(Batch[Steel], F.Point(-0.26, 0.35, DeckZ), F.Point(0.0, 0.65, DeckZ + 1.32), 0.020);
        Beam(Batch[Steel], F.Point(0.26, 0.35, DeckZ), F.Point(0.0, 0.65, DeckZ + 1.32), 0.020);
        Beam(Batch[Steel], F.Point(0.0, 0.85, DeckZ), F.Point(0.0, 0.65, DeckZ + 1.32), 0.020);
        F.Box(Batch[WhiteClad], -0.14, 0.14, 0.38, 0.86, DeckZ + 1.32, DeckZ + 1.56);
        F.Box(Batch[Steel], -0.07, 0.07, 0.86, 1.24, DeckZ + 1.37, DeckZ + 1.51);
        const int32 Vest = (Index % 2 == 0) ? Orange : Blue;
        F.Taper(Batch[CrowdDark], 0.0, -0.05, DeckZ, DeckZ + 0.82, 0.16, 0.12, 0.14, 0.11, 4, false, false);
        F.Taper(Batch[Vest], 0.0, -0.05, DeckZ + 0.82, DeckZ + 1.44, 0.15, 0.11, 0.18, 0.12, 4, false, true);
        F.Taper(Batch[Skin], 0.0, -0.05, DeckZ + 1.44, DeckZ + 1.66, 0.09, 0.09, 0.08, 0.08, 4, false, true);

        Scene.AddSightBarrier(F.Point(-1.18, 1.18, RailZ), F.Point(1.18, 1.18, RailZ));
        ++Built;
    }
    return Built;
}

int32 BuildMarshalProps(const FTrackGeometry& Track, FVenueScene& Scene, FBatch* Batch)
{
    int32 Built = 0;
    for (int32 Index = 0; Index < UE_ARRAY_COUNT(VenueTrackside::FlagPosts); ++Index)
    {
        const FPostSite Site = LocatePost(Track, Scene, VenueTrackside::FlagPosts[Index]);
        if (!Site.bOk) { continue; }
        const FFixture& F = Site.F;
        // Fire extinguishers and safety cones on the pad beside the marshal booth.
        const double Side = -Site.Upstream;
        for (int32 K = 0; K < 2; ++K)
        {
            const double X = Side * (2.05 + 0.34 * K);
            F.Taper(Batch[Orange], X, 0.65, 0.04, 0.62, 0.09, 0.09, 0.09, 0.09, 6, false, true);
            F.Box(Batch[Steel], X - 0.03, X + 0.03, 0.62, 0.68, 0.62, 0.70);
        }
        for (int32 K = 0; K < 2; ++K)
        {
            const double X = Side * (2.20 + 0.55 * K);
            F.Box(Batch[Orange], X - 0.16, X + 0.16, 1.14, 1.46, 0.04, 0.08);
            F.Taper(Batch[Orange], X, 1.30, 0.08, 0.42, 0.12, 0.12, 0.05, 0.05, 4, false, false);
            F.Taper(Batch[Stripe], X, 1.30, 0.42, 0.58, 0.05, 0.05, 0.03, 0.03, 4, false, true);
        }
        // Two stacked spare tyres behind the booth edge.
        for (int32 K = 0; K < 2; ++K)
        {
            const double Z0 = 0.04 + 0.28 * K;
            F.Taper(Batch[Steel], -Side * 2.15, -0.55, Z0, Z0 + 0.27, 0.34, 0.34, 0.34, 0.34, 6, true, true);
        }
        ++Built;
    }
    return Built;
}

int32 BuildSafetyVehicles(const FTrackGeometry& Track, FVenueScene& Scene, FBatch* Batch)
{
    struct FServiceBay { double S, T; bool bMedical; };
    const FServiceBay Bays[] = {
        {640.0, -33.5, false},  // Safety car near fast-straight marshal post
        {1760.0, -33.5, true},  // Medical/rescue van near hairpin/mid-sector
        {3190.0, -33.5, false}, // Support vehicle near final sector
    };
    int32 Built = 0;
    for (const FServiceBay& Bay : Bays)
    {
        FFixture F;
        double Base = 0.0;
        if (!LocalFoundation(Track, Scene, F, Bay.S, Bay.T, 2.6, 1.3, Base)) { continue; }
        if (!TrackClearOfOtherRoad(Track, Bay.S, F.Origin, 2200.0)) { continue; }
        F.Box(Batch[Pad], -2.6, 2.6, -1.35, 1.35, Base, 0.05);
        for (const double WX : {-1.45, 1.45})
        {
            for (const double WY : {-0.88, 0.88})
            {
                F.Box(Batch[Steel], WX - 0.32, WX + 0.32, WY - 0.14, WY + 0.14, 0.05, 0.68);
            }
        }
        if (Bay.bMedical)
        {
            // White rescue/medical van with orange stripe and blue lightbar.
            F.Box(Batch[WhiteClad], -2.25, 2.25, -0.92, 0.92, 0.30, 1.98);
            F.Box(Batch[Orange], -2.26, 2.26, -0.93, 0.93, 0.92, 1.10);
            F.Box(Batch[DeepGlass], 1.35, 2.26, -0.82, 0.82, 1.24, 1.82);
            F.Box(Batch[Blue], 0.35, 0.65, -0.55, 0.55, 1.98, 2.12);
        }
        else
        {
            // Orange safety/marshal coupe with dark cabin and amber/white lightbar.
            F.Box(Batch[Orange], -2.15, 2.15, -0.88, 0.88, 0.24, 0.92);
            F.Box(Batch[DeepGlass], -0.95, 0.90, -0.74, 0.74, 0.92, 1.34);
            F.Box(Batch[Stripe], -0.15, 0.12, -0.48, 0.48, 1.34, 1.44);
        }
        ++Built;
    }
    return Built;
}

int32 BuildTracksideTents(const FTrackGeometry& Track, FVenueScene& Scene, FBatch* Batch)
{
    struct FTentSite { double S; bool bLeft; int32 Color; };
    const FTentSite Sites[] = {
        {860.0, false, Orange},
        {1390.0, false, Blue},
        {2460.0, false, Orange},
        {2720.0, false, Blue},
        {3680.0, false, Orange},
    };
    int32 Built = 0;
    for (const FTentSite& Site : Sites)
    {
        if (VenueTrackside::NearRig(Site.S, Site.bLeft, 60.0) || VenueTrackside::SightCleared(Site.S, Site.bLeft, true))
        {
            continue;
        }
        const FVenueWall* Wall = PostWall(Track, Site.bLeft, Site.S);
        FVector Bottom, In;
        if (!Wall || !WallAnchor(*Wall, Site.S, Bottom, In)) { continue; }

        const FVector Across = In;
        const FVector Along = FVector::CrossProduct(In, FVector::UpVector).GetSafeNormal2D();
        FFixture F{Bottom - In * 560.0, Along, Across};

        double Min = TNumericLimits<double>::Max(), Max = -TNumericLimits<double>::Max();
        bool bOk = true;
        for (const double X : {-2.4, 2.4})
        {
            for (const double Y : {-1.6, 1.6})
            {
                const FVector P = F.Point(X, Y, 0.0);
                const double Z = Grade(Scene, F, X, Y);
                if (!FMath::IsFinite(Z) || !TrackClearOfOtherRoad(Track, Site.S, P, 2400.0))
                {
                    bOk = false;
                    break;
                }
                Min = FMath::Min(Min, Z);
                Max = FMath::Max(Max, Z);
            }
            if (!bOk) { break; }
        }
        if (!bOk || Max - Min > 1.5 || Min < -6.0 || Max > 6.0) { continue; }
        F.Origin.Z += 100.0 * (Max + 0.03);

        // Concrete pad, 4 steel legs, pitched canopy, and two flagpoles beside the tent.
        F.Box(Batch[Pad], -2.4, 2.4, -1.6, 1.6, Min - Max - 0.20, 0.04);
        for (const double X : {-2.1, 2.1})
        {
            for (const double Y : {-1.35, 1.35})
            {
                F.Box(Batch[FrameLight], X - 0.04, X + 0.04, Y - 0.04, Y + 0.04, 0.04, 2.15);
            }
        }
        F.Box(Batch[WhiteClad], -2.25, 2.25, -1.48, 1.48, 2.12, 2.38);
        F.Box(Batch[Site.Color], -2.28, 2.28, -1.50, 1.50, 1.96, 2.14);
        F.Taper(Batch[Site.Color], 0.0, 0.0, 2.38, 2.92, 2.25, 1.48, 0.20, 0.20, 4, false, true);
        for (const double FX : {-2.85, 2.85})
        {
            F.Box(Batch[FrameLight], FX - 0.035, FX + 0.035, 0.85, 0.92, Min - Max - 0.20, 4.65);
            F.Box(Batch[Site.Color], FX + 0.035, FX + 0.95, 0.87, 0.90, 3.65, 4.55);
        }
        Scene.AddSightBarrier(F.Point(-2.28, 1.50, 2.92), F.Point(2.28, 1.50, 2.92));
        ++Built;
    }
    return Built;
}
