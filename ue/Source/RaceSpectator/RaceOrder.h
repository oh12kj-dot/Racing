#pragma once

// Who is ahead, by (laps, metres), and by how much.
// Plain C++17 with no engine types: tools/app_math_test.cpp builds and tests it with any compiler.

#include <cmath>
#include <cstdint>

namespace RaceOrder
{
	struct FPlace { uint32_t Laps = 0; double S = 0.; };

	/** (laps, s) in that order, as the classification has it. */
	inline bool AtOrPast(const FPlace& A, const FPlace& B) { return A.Laps != B.Laps ? A.Laps > B.Laps : A.S >= B.S; }

	/** Whole laps Car is behind Ahead: the distance between them divided by a lap, floored. */
	inline int32_t LapsDown(const FPlace& Ahead, const FPlace& Car)
	{
		return static_cast<int32_t>(Ahead.Laps) - static_cast<int32_t>(Car.Laps) - (Car.S > Ahead.S ? 1 : 0);
	}

	/** Metres from Car to Ahead along the race. */
	inline double Metres(const FPlace& Ahead, const FPlace& Car, double Lap)
	{
		return (static_cast<double>(Ahead.Laps) - static_cast<double>(Car.Laps)) * Lap + (Ahead.S - Car.S);
	}

	/** The short way round from one car to another, in -Lap/2 .. Lap/2. */
	inline double ShortWay(double D, double Lap)
	{
		D = std::fmod(D, Lap);
		if (D > Lap * .5) { D -= Lap; }
		else if (D < -Lap * .5) { D += Lap; }
		return D;
	}

	/** The first frame of (Lo, Hi] with Reached. Reached(Lo) is false, Reached(Hi) true, and it never goes back. */
	template <typename FReached>
	int64_t FirstFrame(int64_t Lo, int64_t Hi, FReached&& Reached)
	{
		while (Hi - Lo > 1)
		{
			const int64_t Mid = Lo + (Hi - Lo) / 2;
			(Reached(Mid) ? Hi : Lo) = Mid;
		}
		return Hi;
	}

	/** The result: more laps first, then the earlier flag. */
	inline bool FinishedBefore(uint32_t LapsA, int64_t FlagA, uint32_t LapsB, int64_t FlagB)
	{
		return LapsA != LapsB ? LapsA > LapsB : FlagA < FlagB;
	}
}
