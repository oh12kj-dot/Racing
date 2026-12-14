#pragma once
#include "CoreMinimal.h"

namespace RoadSportRoster
{
    // Keep the fixed entry order aligned with the bundled Rust road field.
    // When custom entries are added, use replay car model IDs instead of slots.
    inline constexpr const TCHAR* SpecNames[]={
        TEXT("road_supra"),TEXT("road_z"),TEXT("road_mustang"),TEXT("road_m2"),TEXT("road_718")
    };
    inline constexpr int32 FamilyCount=UE_ARRAY_COUNT(SpecNames);

    constexpr int32 FamilyBySlot(int32 Slot) { return Slot % FamilyCount; }
    constexpr bool IsTurbo(int32 Family) { return Family==0 || Family==1 || Family==3; }
}
