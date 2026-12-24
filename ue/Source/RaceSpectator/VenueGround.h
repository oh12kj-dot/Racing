#pragma once

#include "CoreMinimal.h"
#include "Materials/MaterialInterface.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

// Turf and gravel with patches of dry, lush and bare ground (venue-liveliness-2, I). The varied materials
// are copies; -SimAppNoGroundVariation goes back to the even ones.
namespace VenueGround
{
    inline bool Varied()
    {
        static const bool bVaried=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoGroundVariation"));
        return bVaried;
    }
    // The terrain and the spectator banks share this, so the pattern runs on from one to the other.
    inline UMaterialInterface* Turf()
    {
        UMaterialInterface* M=Varied() ? LoadObject<UMaterialInterface>(nullptr,
            TEXT("/Game/Spike/Materials/M_AoyamaGroundVaried.M_AoyamaGroundVaried")) : nullptr;
        return M ? M : LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_AoyamaGround.M_AoyamaGround"));
    }
    // Null when switched off: the caller keeps its own surface material.
    inline UMaterialInterface* Gravel()
    {
        return Varied() ? LoadObject<UMaterialInterface>(nullptr,
            TEXT("/Game/Spike/Materials/Aoyama/M_AoyamaGravelVaried.M_AoyamaGravelVaried")) : nullptr;
    }
}
