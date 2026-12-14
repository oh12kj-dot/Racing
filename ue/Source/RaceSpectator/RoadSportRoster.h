#pragma once
#include "CoreMinimal.h"
#include "sim_ffi.h"

namespace RoadSportRoster
{
    // The names are the stable model IDs. The Rust simulation supplies
    // their grid order independently, so painted models and physics stay aligned.
    inline constexpr const TCHAR* SpecNames[]={
        TEXT("road_supra"),TEXT("road_z"),TEXT("road_mustang"),TEXT("road_m2"),TEXT("road_718"),
        TEXT("road_r8"),TEXT("road_gtr"),TEXT("road_fl5"),TEXT("road_gr86")
    };
    enum EFamily : int32 { Supra, Z, Mustang, M2, Cayman, R8, Gtr, Civic, Gr86 };
    inline constexpr const TCHAR* DisplayNames[]={
        TEXT("GR Supra"),TEXT("Nissan Z"),TEXT("Mustang GT"),TEXT("BMW M2"),TEXT("718 Cayman"),
        TEXT("Audi R8 V10"),TEXT("Nissan GT-R"),TEXT("Civic Type R"),TEXT("Toyota GR86")
    };

    inline constexpr int32 FamilyCount=UE_ARRAY_COUNT(SpecNames);

    static_assert(FamilyCount==Gr86+1 && FamilyCount==UE_ARRAY_COUNT(DisplayNames) && FamilyCount<32);
    constexpr bool IsFamily(int32 Family) { return Family>=0 && Family<FamilyCount; }
    inline int32 FamilyBySlot(int32 Slot) { return static_cast<int32>(sim_road_family_for_slot(static_cast<uint32>(Slot))); }
    constexpr bool IsTurbo(int32 Family) { return Family==Supra || Family==Z || Family==M2 || Family==Gtr || Family==Civic; }
}
