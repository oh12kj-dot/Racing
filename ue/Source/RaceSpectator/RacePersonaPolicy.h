#pragma once
#include <cstdint>

// The immediately previous ABI supports the ordinary layout, including setups.
// The new ABI's personality exports must be complete before any are used.
namespace RacePersonaPolicy
{
    constexpr bool AcceptAbi(uint32_t Actual, uint32_t Current) { return Actual >= 7 && Actual <= Current && Current <= 10; }
    constexpr bool Available(uint32_t Actual, uint32_t Current, bool Count, bool Lineup, bool SetupLineup, bool Create, bool SetupCreate)
    {
        return (Actual >= 8 && AcceptAbi(Actual, Current)) && Count && Lineup && SetupLineup && Create && SetupCreate;
    }
}
