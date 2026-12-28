#pragma once
#include <cstdint>

// The immediately previous ABI supports the ordinary layout, including setups.
// The new ABI's personality exports must be complete before any are used.
namespace RacePersonaPolicy
{
    constexpr bool AcceptAbi(uint32_t Actual, uint32_t Current) { return Actual == Current || Actual == 7 || (Current == 9 && Actual == 8); }
    constexpr bool Available(uint32_t Actual, uint32_t Current, bool Count, bool Lineup, bool SetupLineup, bool Create, bool SetupCreate)
    {
        return (Actual == Current || (Current == 9 && Actual == 8)) && Count && Lineup && SetupLineup && Create && SetupCreate;
    }
}
