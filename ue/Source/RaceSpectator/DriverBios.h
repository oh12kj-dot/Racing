#pragma once

#include "CoreMinimal.h"
#include "RaceRoster.h"

// Fictional driver backstories (docs/driver-backstories.md). The story of a driver depends on the pool index alone
// (RaceRoster::Pool), so every line is pre-rendered: bio-<pool>-<kind> and bioa-<kind>-<option>-<wording>.
// Mirror of tools/ue_build/driver_bios.py: both carry the same self-test vectors.
namespace DriverBios
{
	inline constexpr int32 Kinds = 3;    // 0 origin, 1 career, 2 person
	inline constexpr int32 Options = 8;
	inline const TCHAR* const NationOrder[] = {
		TEXT("JPN"), TEXT("USA"), TEXT("DEU"), TEXT("FRA"), TEXT("ITA"), TEXT("ESP"), TEXT("NOR"), TEXT("SWE"),
		TEXT("DNK"), TEXT("FIN"), TEXT("NLD"), TEXT("POL"), TEXT("POR"), TEXT("KOR"), TEXT("IND"), TEXT("IRL")};

	inline int32 NationIndex(const TCHAR* Code)
	{
		for (int32 N = 0; N < int32(UE_ARRAY_COUNT(NationOrder)); ++N)
			if (FCString::Strcmp(Code, NationOrder[N]) == 0) return N;
		return INDEX_NONE;
	}

	inline int32 Val(int32 N, int32 R, int32 K, int32 J, int32 Bit)
	{
		return 2 * ((R + K * N + J * (N >> 2)) % 4) + ((N >> Bit) & 1);
	}

	// Nation index and the rank inside the nation (pool order) of a pool entry.
	inline bool Rank(int32 Pool0, int32& N, int32& R)
	{
		if (Pool0 < 0 || Pool0 >= RaceRoster::PoolCount || !RaceRoster::Pool[Pool0].Nation) return false;
		N = NationIndex(RaceRoster::Pool[Pool0].Nation->Code);
		if (N == INDEX_NONE) return false;
		R = 0;
		for (int32 I = 0; I < Pool0; ++I)
			if (RaceRoster::Pool[I].Nation && FCString::Strcmp(RaceRoster::Pool[I].Nation->Code, RaceRoster::Pool[Pool0].Nation->Code) == 0) ++R;
		return true;
	}

	// Home, start, result, quirk (each 0-7), the digits of the code table in the contract.
	inline bool Codes(int32 Pool0, int32 Out[4])
	{
		int32 N, R;
		if (!Rank(Pool0, N, R)) return false;
		Out[0] = Val(N, R, 2, 2, 3); Out[1] = Val(N, R, 0, 0, 0); Out[2] = Val(N, R, 1, 0, 2); Out[3] = Val(N, R, 0, 1, 1);
		return true;
	}

	// The option of the story `Kind` of this driver: start (0), result (1) or quirk (2).
	inline int32 Option(int32 Pool0, int32 Kind)
	{
		int32 C[4];
		return Kind >= 0 && Kind < Kinds && Codes(Pool0, C) ? C[1 + Kind] : INDEX_NONE;
	}

	// Which story is told about this driver in this race.
	inline int32 Kind(uint64 Seed, int32 Pool0)
	{
		uint64 Z = (Seed ^ 0x42494F5F4B494E44ull) + uint64(Pool0 + 1) * 0x9E3779B97F4A7C15ull;
		Z = (Z ^ (Z >> 30)) * 0xBF58476D1CE4E5B9ull;
		Z = (Z ^ (Z >> 27)) * 0x94D049BB133111EBull;
		Z ^= Z >> 31;
		return int32(Z % uint64(Kinds));
	}

	inline int32 NoteBit(int32 Kind, int32 Option, int32 Wording) { return Kind * 16 + Option * 2 + (Wording - 1); }

	inline bool SelfTest()
	{
		struct FCode { int32 Pool; const TCHAR* Digits; };
		const FCode Codes8[] = {{1, TEXT("0000")}, {2, TEXT("2222")}, {4, TEXT("4120")}, {10, TEXT("4405")},
			{21, TEXT("2354")}, {56, TEXT("6751")}, {62, TEXT("7714")}, {63, TEXT("3635")}};
		for (const FCode& E : Codes8)
		{
			int32 C[4];
			if (!Codes(E.Pool - 1, C)) return false;
			const FString Got = FString::Printf(TEXT("%d%d%d%d"), C[0], C[1], C[2], C[3]);
			if (Got != E.Digits) return false;
		}
		struct FKind { uint64 Seed; int32 Pool, Want; };
		const FKind Kinds8[] = {{1812594824ull, 1, 2}, {1812594824ull, 4, 1}, {1812594824ull, 16, 0}, {1812594824ull, 51, 0},
			{1ull, 1, 0}, {1ull, 4, 2}, {1ull, 24, 1}, {1ull, 51, 1}};
		for (const FKind& E : Kinds8)
			if (Kind(E.Seed, E.Pool - 1) != E.Want) return false;
		return true;
	}
}
