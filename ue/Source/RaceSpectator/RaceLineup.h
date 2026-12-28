#pragma once
#include "CoreMinimal.h"
#include "SimRecording.h"

/** The class of a car, in the numbers of SimFieldSlot::klass. */
enum class ERaceClass : uint8 { GT3, Formula, Road };

/** Which car stands on which grid slot of this race: its model (a GT3 body style, a road family, 0 for Formula) and, with
 *  two classes, its class. FRaceStartup sets it once, before the cars are built. Empty: the product's own 24 cars. */
namespace RaceLineup
{
	inline TArray<int32> Models;
	inline TArray<ERaceClass> Classes; // as long as Models, and only in a race of two classes

	inline bool IsChosen() { return Models.Num() > 0; }
	inline bool IsMixed() { return Classes.Num() > 0; }
	/** Cars on the grid. */
	inline int32 Num() { return IsChosen() ? Models.Num() : SimMaxCars; }
	/** INDEX_NONE for a slot without a car. */
	inline int32 ModelOf(int32 Slot) { return Models.IsValidIndex(Slot) ? Models[Slot] : INDEX_NONE; }
	/** The car's class; RaceClass is the one of the whole race, the faster one of two. */
	inline ERaceClass ClassOf(int32 Slot, ERaceClass RaceClass) { return Classes.IsValidIndex(Slot) ? Classes[Slot] : RaceClass; }
	/** The slots of a class as bits. */
	inline uint32 SlotsOf(ERaceClass Class, ERaceClass RaceClass)
	{
		uint32 Slots = 0;
		for (int32 Slot = 0; Slot < SimMaxCars; ++Slot) { if (ClassOf(Slot, RaceClass) == Class) { Slots |= 1u << Slot; } }
		return Slots;
	}
	/** The car that stops in a pit box: the box of its own number, except beside Formula cars, which take the boxes from
	 *  the pit exit back while the others take the first ones (formula_pair_box in crates/sim-session/src/mixed.rs).
	 *  INDEX_NONE for a box without a car in such a race. */
	inline int32 CarOfBox(int32 Box)
	{
		if (!IsMixed() || Classes[0] != ERaceClass::Formula) { return Box; }
		int32 Formulas = 0;
		for (const ERaceClass Class : Classes) { Formulas += Class == ERaceClass::Formula; }
		if (SimMaxCars - 1 - Box < Formulas) { return SimMaxCars - 1 - Box; }
		return Formulas + Box < Num() ? Formulas + Box : INDEX_NONE;
	}
}
