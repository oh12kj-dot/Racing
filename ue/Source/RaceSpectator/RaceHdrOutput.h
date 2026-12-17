#pragma once

#include "CoreMinimal.h"

#include <limits>

// HDR display output policy. This is deliberately free of Slate/UGameUserSettings
// state so the boundary cases can be tested without opening a display.
namespace RaceHdrOutput
{
	constexpr int32 DefaultPeakNits = 1000;
	constexpr int32 HighPeakNits = 2000;
	constexpr int32 NitsSelectionThreshold = 1400;
	constexpr float MinimumPaperWhiteNits = 100.f;
	constexpr float DefaultPaperWhiteNits = 203.f; // BT.2408 HDR reference white.
	constexpr float MaximumPaperWhiteNits = 400.f;
	constexpr float PaperWhiteSteps[] = { 150.f, DefaultPaperWhiteNits, 260.f };

	inline int32 SelectNits(float OsMaxLuminance)
	{
		return (FMath::IsFinite(OsMaxLuminance) && OsMaxLuminance >= static_cast<float>(NitsSelectionThreshold))
			? HighPeakNits
			: DefaultPeakNits;
	}

	inline float ClampPaperWhite(float Nits)
	{
		return FMath::IsFinite(Nits)
			? FMath::Clamp(Nits, MinimumPaperWhiteNits, MaximumPaperWhiteNits)
			: DefaultPaperWhiteNits;
	}

	inline int32 PaperWhiteStepCount()
	{
		return UE_ARRAY_COUNT(PaperWhiteSteps);
	}

	inline float PaperWhiteValue(int32 Index)
	{
		return PaperWhiteSteps[FMath::Clamp(Index, 0, PaperWhiteStepCount() - 1)];
	}

	inline int32 PaperWhiteIndex(float Nits)
	{
		Nits = ClampPaperWhite(Nits);
		int32 BestIndex = 0;
		float BestDistance = FMath::Abs(Nits - PaperWhiteSteps[0]);
		for (int32 I = 1; I < PaperWhiteStepCount(); ++I)
		{
			const float Distance = FMath::Abs(Nits - PaperWhiteSteps[I]);
			if (Distance < BestDistance)
			{
				BestDistance = Distance;
				BestIndex = I;
			}
		}
		return BestIndex;
	}

	inline bool SelfTest()
	{
		constexpr float NaN = std::numeric_limits<float>::signaling_NaN();
		constexpr float Infinity = std::numeric_limits<float>::infinity();
		if (SelectNits(0.f) != DefaultPeakNits) return false;
		if (SelectNits(1399.f) != DefaultPeakNits) return false;
		if (SelectNits(1400.f) != HighPeakNits) return false;
		if (SelectNits(10000.f) != HighPeakNits) return false;
		if (SelectNits(-1.f) != DefaultPeakNits) return false;
		if (SelectNits(NaN) != DefaultPeakNits) return false;
		if (SelectNits(Infinity) != DefaultPeakNits) return false;

		if (!FMath::IsNearlyEqual(ClampPaperWhite(0.f), MinimumPaperWhiteNits)) return false;
		if (!FMath::IsNearlyEqual(ClampPaperWhite(500.f), MaximumPaperWhiteNits)) return false;
		if (!FMath::IsNearlyEqual(ClampPaperWhite(DefaultPaperWhiteNits), DefaultPaperWhiteNits)) return false;
		if (!FMath::IsNearlyEqual(ClampPaperWhite(NaN), DefaultPaperWhiteNits)) return false;

		if (PaperWhiteStepCount() != 3) return false;
		for (int32 I = 0; I < PaperWhiteStepCount(); ++I)
		{
			if (PaperWhiteIndex(PaperWhiteValue(I)) != I) return false;
		}
		if (PaperWhiteIndex(160.f) != 0) return false;
		if (PaperWhiteIndex(220.f) != 1) return false;
		if (PaperWhiteIndex(240.f) != 2) return false;
		return PaperWhiteIndex(NaN) == 1 && PaperWhiteValue(-1) == PaperWhiteSteps[0] && PaperWhiteValue(99) == PaperWhiteSteps[2];
	}
}