#pragma once
// Numbers that the speech files share: a repeatable choice, the slots of a spoken number and the tyre windows.
#include "CoreMinimal.h"

namespace RaceCues
{
    inline uint64 SpeechHash(int64 Frame,int32 Salt,uint64 Seed)
    {
        uint64 X=uint64(Frame)*0x9e3779b97f4a7c15ull ^ (uint64(Salt+1)<<32) ^ Seed;
        X=(X^(X>>30))*0xbf58476d1ce4e5b9ull;
        X=(X^(X>>27))*0x94d049bb133111ebull;
        return X^(X>>31);
    }

    // Idea 6: slot of a spoken number. P1-P24 (FRaceAudio::CastPositionSlot), then 0.2-2.9 s in tenths, then 3-9 whole seconds.
    inline int32 GapSlot(double Seconds)
    {
        if(!FMath::IsFinite(Seconds) || Seconds<.15 || Seconds>=9.5) return INDEX_NONE;
        const int32 Tenths=FMath::RoundToInt(Seconds*10.);
        if(Tenths<30) return 24+FMath::Clamp(Tenths,2,29)-2;
        return 52+FMath::Clamp(FMath::RoundToInt(Seconds),3,9)-3;
    }
    // The value a gap slot actually says, so a trend is judged on what the driver heard.
    inline double SlotSeconds(int32 Slot) { return Slot<52 ? (Slot-24+2)/10. : double(Slot-52+3); }
    inline const TCHAR* NumberName(int32 Slot,TCHAR* Buffer,int32 Size)
    {
        if(Slot<24) FCString::Snprintf(Buffer,Size,TEXT("p%d"),Slot+1);
        else if(Slot<52) FCString::Snprintf(Buffer,Size,TEXT("g%d"),Slot-24+2);
        else FCString::Snprintf(Buffer,Size,TEXT("s%d"),Slot-52+3);
        return Buffer;
    }

    // Match the simulator compounds' t_opt_c: road summer no longer borrows the default racing temperature.
    inline double TyreWindow(uint32 Compound) { return Compound==3 ? 58. : Compound==2 ? 72. : Compound==1 ? 90. : 85.; }
}
