#pragma once

#include "CoreMinimal.h"

// The real teams of the Formula class: two cars each, slots 0 to 21. Slots 22 and up keep the fictional car.
// The body tables are in Formula<car>.h; the names of the other classes stay in RaceRoster.
namespace FormulaRoster
{
    enum ETeam : int32 { McLaren, Mercedes, RedBull, Ferrari, Williams, RacingBulls, AstonMartin, Haas, Audi, Alpine, Cadillac, TeamCount };

    struct FTeam
    {
        const TCHAR* Name;
        const TCHAR* Car;       // shown with the maker's name
        FColor Colour;          // timing tower, venue screens, car panel (sRGB)
        bool bBuilt;            // false: still the fictional body, colour and team name
    };

    inline constexpr const TCHAR* FictionalCar=TEXT("F1");

    /** The team of a slot, or null while that slot still runs the fictional car. */
    inline const FTeam* Find(int32 Slot)
    {
        static const FTeam Teams[]={
            {TEXT("McLaren"),TEXT("McLaren MCL40"),FColor(255,128,0),true},
            {TEXT("Mercedes"),TEXT("Mercedes F1 W17"),FColor(0,210,190),true},
            {TEXT("Red Bull Racing"),TEXT("Red Bull Racing RB22"),FColor(54,113,198),true},
            {TEXT("Ferrari"),TEXT("Ferrari SF-26"),FColor(212,14,12),true},
            {TEXT("Williams"),TEXT("Williams FW48"),FColor(0,108,196),true},
            {TEXT("Racing Bulls"),TEXT("Racing Bulls VCARB 03"),FColor(228,230,234),true},
            {TEXT("Aston Martin"),TEXT("Aston Martin AMR26"),FColor(0,118,112),true},
            {TEXT("Haas"),TEXT("Haas VF-26"),FColor(230,231,234),true},
            {TEXT("Audi"),TEXT("Audi R26"),FColor(168,170,172),true},
            {TEXT("Alpine"),TEXT("Alpine A526"),FColor(244,146,198),true},
            {TEXT("Cadillac"),TEXT("Cadillac MAC-26"),FColor(230,231,234),true}
        };
        static_assert(UE_ARRAY_COUNT(Teams)==TeamCount);
        const int32 Team=Slot/2;
        return Slot>=0 && Team<TeamCount && Teams[Team].bBuilt ? &Teams[Team] : nullptr;
    }

    inline FString CarName(int32 Slot)
    {
        const FTeam* Team=Find(Slot);
        return Team ? Team->Car : FictionalCar;
    }
}
