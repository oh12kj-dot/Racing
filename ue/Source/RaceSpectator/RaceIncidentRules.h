#pragma once

// When a car counts as off the road, spun or slow (docs/director-v1.md).
// Plain C++17 with no engine types: tools/app_math_test.cpp builds and tests it with any compiler.

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <vector>

namespace RaceIncidentRules
{
	/** The normal speed at one place: the median of the last 64 cars that drove into it. */
	struct FPace
	{
		std::vector<double> Speeds;
		int32_t Next = 0, Count = 0;
		double Median = 0.;

		static constexpr int32_t Kept = 64, Enough = 24;

		/** True for the car that makes the pace known. */
		bool Add(double Speed)
		{
			if (static_cast<int32_t>(Speeds.size()) < Kept) { Speeds.push_back(Speed); }
			else { Speeds[static_cast<size_t>(Next)] = Speed; }
			Next = (Next + 1) % Kept;
			++Count;
			std::vector<double> Sorted = Speeds;
			std::sort(Sorted.begin(), Sorted.end());
			Median = Sorted[Sorted.size() / 2];
			return Count == Enough;
		}
		bool IsKnown() const { return Count >= Enough && Median > 1.; }
	};

	/** Which of Num places of PlaceM metres the position S is in. */
	inline int32_t PlaceAt(double S, double Lap, double PlaceM, int32_t Num)
	{
		return std::clamp(static_cast<int32_t>(std::fmod(std::fmod(S, Lap) + Lap, Lap) / PlaceM), 0, Num - 1);
	}

	enum EKind : uint8_t { Off = 0, Spin = 1, Slow = 2, Retired = 3 };

	struct FSigns
	{
		bool bOff = false, bSpin = false, bSlow = false;
		bool bBelowPace = false; // under 80 % of the pace here

		bool Any() const { return bOff || bSpin || bSlow; }
		EKind Kind() const { return bSpin ? Spin : bSlow ? Slow : Off; }
		/** Off the road without losing speed. */
		bool IsMinor() const { return Kind() == Off && !bBelowPace; }
	};

	/** One car in one frame. */
	struct FLook
	{
		double T = 0., Width = 0.; // metres left of the centre line, and the road's width on that side
		double Yaw = 0.;           // from the track's direction, radians
		double Speed = 0.;
		bool bRacing = true;       // not pitting: the pit road lies outside the track width
		bool bFieldUpToSpeed = false; // 20 s after the start
	};

	struct FCarWatch
	{
		int32_t OffFrames = 0, SlowFrames = 0;

		FSigns Look(const FLook& Car, const FPace& Pace, int32_t FrameHz)
		{
			OffFrames = std::fabs(Car.T) > Car.Width + 1. ? OffFrames + 1 : 0;
			if (!Car.bRacing) { OffFrames = 0; }
			const bool bKnown = Pace.IsKnown();
			const bool bSlowNow = Car.bFieldUpToSpeed && Car.bRacing && bKnown && Car.Speed < .6 * Pace.Median;
			SlowFrames = bSlowNow ? SlowFrames + 1 : 0;
			FSigns Out;
			Out.bOff = OffFrames >= FrameHz / 2;
			Out.bSpin = Car.bRacing && std::fabs(Car.Yaw) > .8;
			Out.bSlow = SlowFrames >= FrameHz;
			Out.bBelowPace = bKnown && Car.Speed < .8 * Pace.Median;
			return Out;
		}
	};

	/** When the incident began: a car counts as off after half a second, as slow after one. */
	inline double BeganAt(EKind Kind, double T) { return Kind == Off ? T - .5 : Kind == Slow ? T - 1. : T; }

	/** New signs within ten seconds of the last ones belong to the same incident. */
	inline bool Continues(uint8_t LastKind, double LastEnd, double T) { return LastKind != Retired && T - LastEnd <= 10.; }
}
