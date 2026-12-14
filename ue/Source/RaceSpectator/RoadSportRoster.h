#pragma once
#include "CoreMinimal.h"
#include "sim_ffi.h"

namespace RoadSportRoster
{
    // The names are the stable model IDs. The Rust simulation supplies
    // their grid order independently, so painted models and physics stay aligned.
    inline constexpr const TCHAR* SpecNames[]={
        TEXT("road_supra"),TEXT("road_z"),TEXT("road_mustang"),TEXT("road_m2"),TEXT("road_718")
    };
    inline constexpr int32 FamilyCount=UE_ARRAY_COUNT(SpecNames);

    inline int32 FamilyBySlot(int32 Slot) { return static_cast<int32>(sim_road_family_for_slot(static_cast<uint32>(Slot))); }
    constexpr bool IsTurbo(int32 Family) { return Family==0 || Family==1 || Family==3; }
}
