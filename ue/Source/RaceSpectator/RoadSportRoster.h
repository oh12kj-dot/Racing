#pragma once
#include "CoreMinimal.h"
#include "RaceLineup.h"
#include "sim_ffi.h"

namespace RoadSportRoster
{
    // The names are the stable model IDs. The Rust simulation supplies
    // their grid order independently, so painted models and physics stay aligned.
    inline constexpr const TCHAR* SpecNames[]={
        TEXT("road_supra"),TEXT("road_z"),TEXT("road_mustang"),TEXT("road_m2"),TEXT("road_718"),
        TEXT("road_r8"),TEXT("road_gtr"),TEXT("road_fl5"),TEXT("road_gr86"),
        TEXT("road_zr1"),TEXT("road_camaro_zl1"),TEXT("road_db11"),TEXT("road_mc20"),
        TEXT("road_296gtb"),TEXT("road_765lt"),TEXT("road_revuelto"),TEXT("road_charger70")
    };
    enum EFamily : int32 { Supra, Z, Mustang, M2, Cayman, R8, Gtr, Civic, Gr86, Zr1, Camaro, Db11, Mc20, Ferrari, McLaren, Lamborghini, Charger };
    inline constexpr const TCHAR* DisplayNames[]={
        TEXT("GR Supra"),TEXT("Nissan Z"),TEXT("Mustang GT"),TEXT("BMW M2"),TEXT("718 Cayman"),
        TEXT("Audi R8 V10"),TEXT("Nissan GT-R"),TEXT("Civic Type R"),TEXT("Toyota GR86"),
        TEXT("Corvette ZR1"),TEXT("Camaro ZL1 1LE"),TEXT("Aston Martin DB11 AMR"),TEXT("Maserati MC20"),
        TEXT("Ferrari 296 GTB"),TEXT("McLaren 765LT"),TEXT("Lamborghini Revuelto"),TEXT("Dodge Charger R/T 1970")
    };

    inline constexpr int32 FamilyCount=UE_ARRAY_COUNT(SpecNames);

    static_assert(Zr1==9 && Camaro==10 && Db11==11 && Mc20==12 && Ferrari==13 && McLaren==14 && Lamborghini==15 && Charger==16 && FamilyCount==Charger+1 && FamilyCount==UE_ARRAY_COUNT(DisplayNames) && FamilyCount<32);
    constexpr bool IsFamily(int32 Family) { return Family>=0 && Family<FamilyCount; }
    // The chosen line-up of this race, or the product's own. INDEX_NONE for a car of another class.
    inline int32 FamilyBySlot(int32 Slot)
    { return RaceLineup::ClassOf(Slot,ERaceClass::Road)!=ERaceClass::Road ? INDEX_NONE : RaceLineup::IsChosen() ? RaceLineup::ModelOf(Slot) : static_cast<int32>(sim_road_family_for_slot(static_cast<uint32>(Slot))); }
    inline bool InField(int32 Family)
    {
        for(int32 Slot=0;Slot<RaceLineup::Num();++Slot) if(FamilyBySlot(Slot)==Family) return true;
        return false;
    }
    constexpr bool IsRightHandDrive(int32 Family) { return Family==Civic || Family==Gr86; }
    constexpr bool IsTurbo(int32 Family) {
        return Family==Supra || Family==Z || Family==M2 || Family==Gtr || Family==Civic || Family==Zr1 || Family==Db11 || Family==Mc20 || Family==Ferrari || Family==McLaren;
    }
}
