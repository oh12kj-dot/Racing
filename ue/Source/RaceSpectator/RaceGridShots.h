#pragma once

// Which picture of the show before the start is on at a given time.
// Plain C++17 with no engine types: tools/app_math_test.cpp builds and tests it with any compiler.

#include <cstdint>

namespace RaceGridShots
{
	struct FNow { int32_t Shot = 0; double In = 0.; }; // In: seconds since that shot began

	/** SecondsOf(i): how long shot i lasts. The last shot stays on. */
	template <typename FSecondsOf>
	FNow At(double In, int32_t Num, FSecondsOf&& SecondsOf)
	{
		FNow Out{0, In};
		while (Out.Shot + 1 < Num && Out.In >= SecondsOf(Out.Shot)) { Out.In -= SecondsOf(Out.Shot); ++Out.Shot; }
		return Out;
	}
}
