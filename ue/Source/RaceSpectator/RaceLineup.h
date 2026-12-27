#pragma once
#include "CoreMinimal.h"
#include "SimRecording.h"

/** Which model stands on which grid slot of this race: a GT3 body style, a road family, 0 for Formula.
 *  FRaceStartup sets it once, before the cars are built. Empty: the product's own 24 cars. */
namespace RaceLineup
{
	inline TArray<int32> Models;

	inline bool IsChosen() { return Models.Num() > 0; }
	/** Cars on the grid. */
	inline int32 Num() { return IsChosen() ? Models.Num() : SimMaxCars; }
	/** The model is on the grid. */
	inline bool Has(int32 Model) { return !IsChosen() || Models.Contains(Model); }
	/** INDEX_NONE for a slot without a car. */
	inline int32 ModelOf(int32 Slot) { return Models.IsValidIndex(Slot) ? Models[Slot] : INDEX_NONE; }
}
