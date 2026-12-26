#pragma once

#include "CoreMinimal.h"

// Names shown for the GT3 cars. Internal ids, spec names and asset names stay
// crest / flare / ridge / mesa / ion. The index is FGT3Cockpit::BodyStyle().
namespace GT3Roster
{
    enum EStyle : int32 { Crest, Flare, Ridge, Mesa, Ion };

    inline constexpr const TCHAR* DisplayNames[]={
        TEXT("Mercedes-AMG GT3 EVO"),TEXT("Porsche 911 GT3 R"),TEXT("BMW M4 GT3 EVO"),
        TEXT("Ford Mustang GT3 EVO"),TEXT("Lamborghini Hurac\u00E1n GT3 EVO2")
    };
    static_assert(UE_ARRAY_COUNT(DisplayNames)==Ion+1);

    inline const TCHAR* DisplayName(int32 Style)
    {
        return Style>=0 && Style<UE_ARRAY_COUNT(DisplayNames) ? DisplayNames[Style] : TEXT("GT3");
    }
}
