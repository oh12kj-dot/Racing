#pragma once
#include "CoreMinimal.h"

/** Times and gaps as the screen shows them. */
namespace RaceText
{
	inline FString Clock(double Seconds)
	{
		Seconds = FMath::Max(0.0, Seconds);
		const int32 Min = static_cast<int32>(Seconds / 60.0);
		return FString::Printf(TEXT("%02d:%04.1f"), Min, Seconds - Min * 60.0);
	}

	inline FString GapText(double Seconds, int32 Down)
	{
		if (Down >= 1)
		{
			return FString::Printf(TEXT("+%d LAP%s"), Down, Down > 1 ? TEXT("S") : TEXT(""));
		}
		return FMath::IsFinite(Seconds) ? FString::Printf(TEXT("+%.3f"), Seconds) : FString(TEXT("-"));
	}

	// Lap-time text: "1:23.456" (minutes when present), "-" when unknown.
	inline FString LapClock(double Seconds)
	{
		if (!FMath::IsFinite(Seconds) || Seconds <= 0.0)
		{
			return TEXT("-");
		}
		// Rounded to milliseconds first, so 119.9996 is "2:00.000" and never "1:60.000".
		const int64 Ms = FMath::RoundToInt64(Seconds * 1000.0);
		return Ms >= 60000 ? FString::Printf(TEXT("%lld:%06.3f"), Ms / 60000, (Ms % 60000) / 1000.0) : FString::Printf(TEXT("%.3f"), Ms / 1000.0);
	}
}
