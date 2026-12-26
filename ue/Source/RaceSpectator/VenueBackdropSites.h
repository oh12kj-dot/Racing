#pragma once

#include "CoreMinimal.h"

// Woods, buildings and information screens beyond the spectators (venue-liveliness-2, J and M).
// Presentation only: no collision, nothing reaches the simulator. Chosen from the on-air seconds of the
// fixed rigs (docs/venue/notes.md): places that are often behind the cars and were empty.
// S is arc length, T the lateral offset from the centre line in metres (+ = left of travel).
// tools/check_trackside_crowd.py --fill reads all three tables and casts the fixed rigs' rays at them.
namespace VenueBackdrop
{
    // Far woodland: at least 65 m from every part of the road, simple trees, no shadows.
    struct FWoods { const TCHAR* Name; double From, To, Near, Far; bool bLeft; double PineShare; int32 Trees; };
    constexpr double WoodsTallestM=13.0;
    constexpr double WoodsRoadClearM=65.0;
    constexpr FWoods Woods[] = {
        {TEXT("behind_ridge"),3390.0,3530.0,102.0,132.0,false,0.40,30},
        {TEXT("behind_approach"),3680.0,3930.0,98.0,134.0,false,0.30,50},
        {TEXT("main_outfield"),225.0,660.0,70.0,125.0,false,0.30,84},
        {TEXT("south_outfield"),2830.0,3160.0,70.0,120.0,false,0.45,58},
        {TEXT("sweeper_exit"),1770.0,1975.0,70.0,115.0,false,0.25,42},
        {TEXT("inner_south"),2870.0,3040.0,72.0,118.0,true,0.30,34},
    };

    // Buildings. Half sizes along the road and across it, height in metres. Each one serves something that
    // is already there (the reason is listed in notes.md).
    enum EBuilding : uint8 { Kiosk, Toilets, LightTower, MediaCentre, Hospitality };
    struct FBuilding { EBuilding Kind; double S, T, HalfX, HalfY, Tall; };
    constexpr FBuilding Buildings[] = {
        {MediaCentre,3706.0,76.0,17.0,6.5,8.6},
        {Hospitality,3762.0,78.0,14.0,6.0,8.2},
        {Kiosk,4086.0,-52.0,7.0,2.0,3.9},
        {Kiosk,178.0,-53.0,7.0,2.0,3.9},
        {Kiosk,1700.0,-60.0,7.0,2.0,3.9},
        {Kiosk,1862.0,-60.0,7.0,2.0,3.9},
        {Kiosk,2872.0,-47.0,7.0,2.0,3.9},
        {Toilets,4108.0,-52.0,5.4,1.2,2.6},
        {Toilets,578.0,-46.0,5.4,1.2,2.6},
        {Toilets,1720.0,-60.0,5.4,1.2,2.6},
        {Toilets,2888.0,-47.0,5.4,1.2,2.6},
        {LightTower,3735.0,66.0,0.9,0.9,18.0},
        {LightTower,3800.0,66.0,0.9,0.9,18.0},
        {LightTower,750.0,-60.0,0.9,0.9,18.0},
        {LightTower,2680.0,-60.0,0.9,0.9,18.0},
        {LightTower,3045.0,-60.0,0.9,0.9,18.0},
    };

    // Information screens for the spectators: the picture faces (AimS, AimT), the middle of the stand or bank
    // named. Foot is the height of the lower edge above the ground.
    struct FScreen { const TCHAR* For; double S, T, AimS, AimT, Foot; };
    constexpr double ScreenWideM=8.0, ScreenTallM=4.5;
    constexpr FScreen Screens[] = {
        {TEXT("main_stand"),3978.0,47.0,3978.0,-38.0,8.6},
        {TEXT("first_bend_terrace"),194.0,-34.0,144.0,-36.0,2.6},
        {TEXT("sweeper_bank"),1702.0,43.0,1720.0,-45.0,4.6},
        {TEXT("hairpin_bank"),3412.0,-37.0,3345.0,-48.0,2.6},
    };
}
