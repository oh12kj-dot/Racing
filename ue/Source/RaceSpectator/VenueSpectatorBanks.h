#pragma once

#include "CoreMinimal.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

// Grass spectator banks on the Aoyama Ring, the way real circuits fill the corners that the broadcast
// shows most (docs/spectator-banks.md). Presentation only: a sloped grass berm laid over the visual
// terrain, standing and sitting spectators that use the existing crowd animation, and a little static
// dressing (a low toe fence, pop-up tents, flags and picnic sheets). Nothing here reaches the simulator,
// the physics, the collision or the track data.
//
// Shared by the facilities (geometry and people), the woodland (no shrubs or rocks on a bank) and the
// race audio (crowd ambience near a bank). tools/check_spectator_banks.py reads this table and checks
// it against the broadcast rigs, the flag posts, the marshal huts and the terrain.
namespace VenueSpectatorBanks
{
    // Arc length From..To on one side of the road. Toe, Crest and Back are distances from the centre
    // line in metres (always positive, whichever side): the berm starts at the toe, reaches Rise metres
    // above the terrain at the crest and comes back down to the terrain at the back. People is the
    // number of animated spectators (the bank is about 270 m long at the hairpin crest, 410 m at the sweeper) (they react to passing cars like the main stands); Fill is the number
    // of still, simpler spectators that thicken the same groups without adding to the per-frame crowd cost.
    struct FBank
    {
        const TCHAR* Name;
        double From, To;
        bool bLeft;
        double Toe, Crest, Back, Rise;
        int32 People, Fill;
    };
    constexpr FBank Banks[] = {
        // Outside of the hairpin (the most shown corner, 21.6 % of trackside shots). The bank starts
        // behind the hairpin marshal hut (its pad ends 40 m out) and stops short of the ridge woodland.
        {TEXT("hairpin"), 3288.0, 3426.0, false, 42.0, 51.0, 57.0, 2.6, 240, 600},
        // Outside of the long sweeper and its exit corner (31.3 % of trackside shots).
        {TEXT("sweeper"), 1598.0, 1942.0, false, 38.0, 47.0, 53.0, 2.4, 200, 600},
    };
    // The berm tapers back into the terrain over this length at each end.
    constexpr double EndRamp = 9.0;

    inline bool Enabled()
    {
        return !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoSpectatorBanks"));
    }

    // Height of the berm above the terrain, in metres, at arc length S and distance D from the centre
    // line on the bank's side. Zero outside the bank. Smooth everywhere so the turf has no creases.
    inline double Rise(const FBank& Bank, double S, double D)
    {
        if (S <= Bank.From || S >= Bank.To || D <= Bank.Toe || D >= Bank.Back) { return 0.0; }
        auto Smooth = [](double V) { V = FMath::Clamp(V, 0.0, 1.0); return V * V * (3.0 - 2.0 * V); };
        const double Across = D <= Bank.Crest
            ? Smooth((D - Bank.Toe) / (Bank.Crest - Bank.Toe))
            : Smooth((Bank.Back - D) / (Bank.Back - Bank.Crest));
        const double Along = Smooth(FMath::Min(S - Bank.From, Bank.To - S) / EndRamp);
        return Bank.Rise * Across * Along;
    }

    // True when (S, T) lies on a bank or within Pad metres of one. T is the signed lateral offset
    // (+ = left of travel), as in the track data.
    inline bool OnBank(double S, double T, double Pad)
    {
        for (const FBank& Bank : Banks)
        {
            if (Bank.bLeft != (T > 0.0)) { continue; }
            const double D = FMath::Abs(T);
            if (S >= Bank.From - Pad && S <= Bank.To + Pad && D >= Bank.Toe - Pad && D <= Bank.Back + Pad) { return true; }
        }
        return false;
    }
}
