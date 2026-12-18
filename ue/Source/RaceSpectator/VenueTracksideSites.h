#pragma once

#include "CoreMinimal.h"

// Fixed Aoyama Ring sites shared by the wall dressing (TrackMesh) and the facilities.
// Presentation only: nothing here reaches the simulator, physics or collision.
namespace VenueTrackside
{
    // Broadcast rig sites: mirrors assets/tracks/aoyama_ring.cameras.json (arc length, side).
    // Opaque trackside furniture keeps clear of these so a fixed rig never looks through a banner
    // or a booth roof; thin fencing is allowed (the director's sight model ignores it).
    struct FRigSite { double S; bool bLeft; };
    constexpr FRigSite Rigs[] = {
        {60.0,false},{290.0,true},{520.0,true},{750.0,true},{980.0,false},{1210.0,true},
        {1440.0,false},{1670.0,true},{1900.0,true},{2130.0,true},{2360.0,false},{2590.0,true},
        {2820.0,false},{3050.0,true},{3280.0,false},{3510.0,true},{3740.0,true},
    };

    inline bool NearRig(double S,bool bLeft,double Margin)
    {
        for (const FRigSite& Rig : Rigs)
            if (Rig.bLeft==bLeft && FMath::Abs(Rig.S-S)<Margin) { return true; }
        return false;
    }

    // Marshal flag posts behind the barrier: a small booth with a flag-light mast, a post number
    // and a guard rail. Ordered by arc length; the number on the board is the index + 1.
    struct FFlagPost { double S; bool bLeft; };
    constexpr FFlagPost FlagPosts[] = {
        {640.0,false},{900.0,true},{1330.0,false},{1360.0,true},{1560.0,false},{1560.0,true},
        {1780.0,true},{1760.0,false},{1960.0,false},{2010.0,true},{2290.0,true},{2640.0,false},
        {3190.0,false},{3200.0,true},{3430.0,false},{3430.0,true},
    };

    // Added fence and banners on a bank that a rig looks through are dropped (review F1: rig 14 over the hairpin
    // island saw cars through the inner-bank fence and banners; the same-side window above does not cover the
    // opposite bank). Banners hung on the pre-existing catch-fence zones are covered too (review R1: rig 9 along
    // its own bank at cars 350 m back saw them through the banner at infield_perimeter 2012 m); those zones keep
    // their fence. Derived by tools/check_trackside_sight.py --derive from rig->car rays over the road,
    // which also fails when a span is missing: a full span drops fence bays and banners on that bank, a
    // bBannerOnly span drops only the opaque banners (the thin fence there stays). The 12 m ends are the
    // frame margin of the 200 mm lens.
    struct FSightClear { double From, To; bool bLeft; bool bBannerOnly; };
    constexpr FSightClear SightClear[] = {
        {1477.0,1578.0,true,false},{3244.0,3450.0,true,false},
        {1436.0,1500.0,true,true},{1772.0,1811.0,true,true},{2000.0,2026.0,true,true},{3186.0,3262.0,true,true},
        {3378.0,3442.0,false,true},
    };

    inline bool SightCleared(double S,bool bLeft,bool bBanner)
    {
        for (const FSightClear& Span : SightClear)
            if (Span.bLeft==bLeft && S>=Span.From && S<=Span.To && (bBanner || !Span.bBannerOnly)) { return true; }
        return false;
    }
}
