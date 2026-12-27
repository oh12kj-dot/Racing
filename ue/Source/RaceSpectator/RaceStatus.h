#pragma once
#include "FieldFinish.h"
#include "RaceOrder.h"
#include "SimRecording.h"

/** Looking up and comparing cars in one recorded frame. */
namespace RaceStatus
{
	// The grid is behind the start/finish line, so the launch crosses it once and the sim's `laps`
	// counts that crossing (sim-session GRID_LINE_CROSSINGS). A race of N laps ends at N + 1
	// crossings; laps shown to the viewer are completed racing laps (`laps` - 1).
	constexpr uint32 GridLineCrossings = FFieldFinish::GridLineCrossings;
	inline uint32 RacingLaps(uint32 Laps) { return Laps > GridLineCrossings ? Laps - GridLineCrossings : 0; }
	inline const SimCarStatus* FindStatus(const FSimFrame& F, uint32 Car)
	{
		if (Car < F.CarCount && F.Status[Car].car == Car)
		{
			return &F.Status[Car];
		}
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			if (F.Status[I].car == Car) { return &F.Status[I]; }
		}
		return nullptr;
	}

	inline RaceOrder::FPlace PlaceOf(const SimCarStatus& Car) { return {Car.laps, Car.s}; }

	// Whole laps a car is behind another: the (laps, s) distance divided by a lap, floored.
	inline int32 LapsDown(const SimCarStatus& Ahead, const SimCarStatus& Car)
	{
		return RaceOrder::LapsDown(PlaceOf(Ahead), PlaceOf(Car));
	}

	// (laps, s) lexicographic order: the same order the classification uses.
	inline bool AtOrPast(const SimCarStatus& A, const SimCarStatus& B)
	{
		return RaceOrder::AtOrPast(PlaceOf(A), PlaceOf(B));
	}

	// Array index of a car's status entry (the arrays are spawn-ordered; never assume id == index).
	inline int32 FindCarIndex(const FSimFrame& F, uint32 Car)
	{
		if (Car < F.CarCount && F.Status[Car].car == Car)
		{
			return static_cast<int32>(Car);
		}
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			if (F.Status[I].car == Car) { return static_cast<int32>(I); }
		}
		return INDEX_NONE;
	}
}
