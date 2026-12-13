#pragma once

#include "CoreMinimal.h"

namespace RaceDisplayPresets
{
	struct FEntry
	{
		FIntPoint Output;
		FIntPoint Render;
		const TCHAR* Command;
		const TCHAR* Label;
		const TCHAR* SettingsLabel;
		bool bUpscaled;
	};

	inline const FEntry Table[] = {
		{{1920, 1080}, {1920, 1080}, TEXT("1080p"), TEXT("1080p"), TEXT("1080p"), false},
		{{2560, 1440}, {2560, 1440}, TEXT("qhd"), TEXT("WQHD"), TEXT("WQHD"), false},
		{{3840, 2160}, {3840, 2160}, TEXT("4k"), TEXT("4K Native"), TEXT("4K 原寸"), false},
		{{3840, 2160}, {2560, 1440}, TEXT("4k-upscaled"), TEXT("4K Upscaled"), TEXT("4K 拡大"), true},
	};
	inline constexpr int32 Count = UE_ARRAY_COUNT(Table);
	inline constexpr int32 Default = 0;
	inline constexpr int32 Wqhd = 1;

	inline int32 Find(FIntPoint Output, bool bUpscaled)
	{
		for (int32 I = 0; I < Count; ++I)
			if (Table[I].Output == Output && Table[I].bUpscaled == bUpscaled) return I;
		return INDEX_NONE;
	}

	inline int32 Next(FIntPoint Output, bool bUpscaled)
	{
		const int32 Index = Find(Output, bUpscaled);
		if (Index != INDEX_NONE) return (Index + 1) % Count;
		// Preserve the existing F9 fallback for a migrated resolution not on the list.
		for (int32 I = 0; I < Count; ++I)
			if (Table[I].Output.X > Output.X) return I;
		return Default;
	}

	inline FIntPoint RenderFor(FIntPoint Output, bool bUpscaled)
	{
		const int32 Index = Find(Output, bUpscaled);
		if (Index != INDEX_NONE) return Table[Index].Render;
		return bUpscaled ? Table[Wqhd].Render : Output; // retain prior custom-settings migration
	}

	inline bool SelfTest()
	{
		if (Count != 4) return false;
		for (int32 I = 0; I < Count; ++I)
		{
			const FEntry& P = Table[I];
			if (Find(P.Output, P.bUpscaled) != I || Next(P.Output, P.bUpscaled) != (I+1)%Count
				|| RenderFor(P.Output, P.bUpscaled) != P.Render) return false;
		}
		return Table[2].Output == Table[3].Output && Table[2].Render == Table[2].Output
			&& Table[3].Render == Table[Wqhd].Render && Table[3].bUpscaled
			&& Find({3440,1440}, false) == INDEX_NONE && Next({3440,1440}, false) == 2
			&& Next({5120,2160}, false) == Default && RenderFor({5120,2160},true) == Table[Wqhd].Render;
	}
}
