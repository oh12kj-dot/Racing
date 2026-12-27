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
		const int32 Min = static_cast<int32>(Seconds / 60.0);
		const double Rest = Seconds - Min * 60.0;
		return Min > 0 ? FString::Printf(TEXT("%d:%05.3f"), Min, Rest) : FString::Printf(TEXT("%.3f"), Rest);
	}
}
