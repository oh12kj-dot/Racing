#pragma once

// Sector times of one car, read from its track position frame by frame.
// Plain C++17 with no engine types: tools/app_math_test.cpp builds and tests it with any compiler.

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <vector>

namespace RaceSectors
{
	/** Where the sectors of a lap end: metres from the start of the track, in rising order. */
	struct FBounds
	{
		std::vector<double> At;
		int32_t Line = -1; // which of them is the start/finish line
		double Lap = 0.;   // metres

		int32_t Num() const { return static_cast<int32_t>(At.size()); }
	};

	/** Splits: fractions of a lap. The line itself is always a bound. No splits: no sectors. */
	inline FBounds Find(const double* Splits, int32_t NumSplits, double Lap, double LineS)
	{
		FBounds Out;
		if (Lap <= 0. || NumSplits <= 0) { return Out; }
		Out.Lap = Lap;
		std::vector<double> All;
		for (int32_t I = 0; I < NumSplits; ++I) { All.push_back(Splits[I] * Lap); }
		double Line = std::fmod(LineS, Lap);
		if (Line < 0.) { Line += Lap; }
		All.push_back(Line);
		std::sort(All.begin(), All.end());
		for (const double B : All)
		{
			if (Out.At.empty() || std::fabs(B - Out.At.back()) > 1e-6) { Out.At.push_back(B); }
		}
		for (int32_t I = 0; I < Out.Num(); ++I)
		{
			if (std::fabs(Out.At[static_cast<size_t>(I)] - Line) <= 1e-6) { Out.Line = I; }
		}
		if (Out.Line < 0) { Out.At.clear(); }
		return Out;
	}

	struct FClock
	{
		double Driven = 0., Before = 0., NextAt = 0.; // metres driven, last position, Driven at the next bound
		int32_t Next = 0, Now = 0;                    // sectors
		int64_t Since = -1;                           // frame of the last bound
		bool bStarted = false;
		bool bWhole = false; // the car has crossed a bound, so the next sector is timed from its start

		/** One frame of a car at S. Done(sector, seconds) for each whole sector that ends in it. */
		template <typename FDone>
		void Step(const FBounds& Bounds, double S, bool bRunning, int64_t Frame, double FrameHz, FDone&& Done)
		{
			const int32_t N = Bounds.Num();
			const double L = Bounds.Lap;
			if (!bRunning || !std::isfinite(S)) { bStarted = false; return; }
			double Raw = std::fmod(S, L);
			if (Raw < 0.) { Raw += L; }
			const auto At = [&Bounds](int32_t I) { return Bounds.At[static_cast<size_t>(I)]; };
			if (!bStarted)
			{
				Driven = Before = Raw;
				Now = N - 1;
				for (int32_t I = 0; I < N; ++I)
				{
					if (At(I) <= Raw) { Now = I; }
				}
				Next = (Now + 1) % N;
				double Ahead = At(Next) - Raw;
				if (Ahead <= 0.) { Ahead += L; }
				NextAt = Raw + Ahead;
				Since = Frame;
				bWhole = false;
				bStarted = true;
				return;
			}
			double D = Raw - Before;
			if (D > L * .5) { D -= L; }
			else if (D < -L * .5) { D += L; }
			Before = Raw;
			Driven += D;
			while (NextAt <= Driven + 1e-9)
			{
				const double Seconds = static_cast<double>(Frame - Since) / FrameHz;
				if (bWhole && Seconds > 1.) { Done(Now, Seconds); }
				Now = Next;
				Next = (Now + 1) % N;
				double Length = At(Next) - At(Now);
				if (Length <= 0.) { Length += L; }
				NextAt += Length;
				Since = Frame;
				bWhole = true;
			}
		}
	};
}
